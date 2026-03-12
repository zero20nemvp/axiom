use crate::derive::candidate::{Candidate, CandidateType, Confidence};
use crate::derive::chunker::SourceChunk;
use crate::derive::pattern_anchors::PatternAnchor;
use crate::world::derive::DomainDeriver;
use crate::world::glossary::Glossary;

/// SLM-primary axiom interpreter.
/// Reuses the same in-process model as world domain derivation.
/// Same binary, same weights, different prompt.
pub struct SlmInterpreter {
    deriver: DomainDeriver,
}

impl SlmInterpreter {
    pub fn new() -> Result<Self, InterpreterError> {
        let deriver = DomainDeriver::load().map_err(|e| {
            InterpreterError::ModelLoad(format!("{e}"))
        })?;
        Ok(Self { deriver })
    }

    /// Interpret all source chunks with pattern anchors as context.
    /// Returns deduplicated, confidence-scored candidates.
    pub fn interpret(
        &self,
        chunks: Vec<SourceChunk>,
        anchors: &[PatternAnchor],
        glossary: &Glossary,
    ) -> Result<Vec<Candidate>, InterpreterError> {
        let mut all_candidates = vec![];

        for chunk in &chunks {
            println!("  interpreting {} chunk ({} tokens)...", chunk.chunk_type, chunk.token_estimate);
            match self.interpret_chunk(chunk, anchors, glossary) {
                Ok(candidates) => {
                    println!("    {} candidates", candidates.len());
                    all_candidates.extend(candidates);
                }
                Err(e) => {
                    eprintln!("    warning: chunk failed: {e}");
                }
            }
        }

        // Deduplicate across chunks — same statement from multiple sources
        let deduped = deduplicate(all_candidates);

        // Sort by confidence (high first)
        let mut sorted = deduped;
        sorted.sort_by(|a, b| b.confidence.cmp(&a.confidence));

        Ok(sorted)
    }

    fn interpret_chunk(
        &self,
        chunk: &SourceChunk,
        anchors: &[PatternAnchor],
        glossary: &Glossary,
    ) -> Result<Vec<Candidate>, InterpreterError> {
        let prompt = build_prompt(chunk, anchors, glossary);

        let response = self.deriver.complete_raw(&prompt).map_err(|e| {
            InterpreterError::Inference(format!("{e}"))
        })?;

        let cleaned = strip_markdown_fences(&response);

        let raw: RawCandidates = serde_json::from_str(&cleaned).map_err(|e| {
            let preview = if response.len() > 200 {
                &response[..200]
            } else {
                &response
            };
            InterpreterError::Parse(format!(
                "SLM returned invalid JSON: {e}\nResponse: {preview}"
            ))
        })?;

        Ok(raw
            .candidates
            .into_iter()
            .map(|c| Candidate {
                candidate_type: match c.candidate_type.as_str() {
                    "behavior" => CandidateType::Behavior,
                    "decision" => CandidateType::Decision,
                    "unknown" => CandidateType::Unknown,
                    _ => CandidateType::Truth,
                },
                raw_text: c.evidence.clone(),
                statement: c.statement,
                source: c.source,
                evidence: c.evidence,
                reasoning: if c.reasoning.is_empty() {
                    None
                } else {
                    Some(c.reasoning)
                },
                actor: c.actor,
                preconditions: c.preconditions.unwrap_or_default(),
                postconditions: c.postconditions.unwrap_or_default(),
                confidence: match c.confidence.as_str() {
                    "high" => Confidence::High,
                    "medium" => Confidence::Medium,
                    _ => Confidence::Low,
                },
            })
            .collect())
    }
}

// ---------------------------------------------------------------------------
// Prompt construction
// ---------------------------------------------------------------------------

fn build_prompt(
    chunk: &SourceChunk,
    anchors: &[PatternAnchor],
    glossary: &Glossary,
) -> String {
    let glossary_terms: Vec<&str> = glossary
        .by_usage()
        .iter()
        .map(|e| e.term.as_str())
        .collect();
    let glossary_text = glossary_terms.join(", ");

    let anchors_text = if anchors.is_empty() {
        "none".to_string()
    } else {
        anchors
            .iter()
            .map(|a| format!("- [{}] {} ({})", a.anchor_type, a.statement, a.source))
            .collect::<Vec<_>>()
            .join("\n")
    };

    let source_content = if chunk.content.is_empty() {
        "none".to_string()
    } else {
        chunk.content.clone()
    };

    let git_messages = chunk
        .git_context
        .as_deref()
        .unwrap_or("none");

    format!(
        r#"<|im_start|>system
You are an axiom extractor.
Extract axioms from source code and git history.
Apply the rules exactly.
Return only valid JSON.
Never invent axioms not present in the source.
Never declare — only propose candidates for human review.
<|im_end|>
<|im_start|>user
DOMAIN VOCABULARY (only extract axioms using these terms):
{glossary_text}

STRUCTURAL ANCHORS (already confirmed by pattern matching):
{anchors_text}

SOURCE FILES:
{source_content}

GIT MESSAGES (last 90 days, filtered to domain terms):
{git_messages}

RULES:
truth     — a fact about the domain that must be true
decision  — something chosen with alternatives foreclosed
behavior  — a transition: actor + preconditions + postconditions
unknown   — something the code implies but does not resolve

Return JSON only. No explanation. No markdown:
{{
  "candidates": [
    {{
      "type": "truth|decision|behavior|unknown",
      "statement": "plain language declaration",
      "confidence": "high|medium|low",
      "source": "file:line or git:hash",
      "evidence": "exact code or commit that implies this",
      "actor": "string or null",
      "preconditions": ["string"],
      "postconditions": ["string"],
      "reasoning": "one sentence — why this is an axiom candidate"
    }}
  ]
}}
<|im_end|>
<|im_start|>assistant
"#
    )
}

// ---------------------------------------------------------------------------
// Response parsing
// ---------------------------------------------------------------------------

fn strip_markdown_fences(response: &str) -> String {
    let trimmed = response.trim();
    let without_prefix = trimmed
        .strip_prefix("```json")
        .or_else(|| trimmed.strip_prefix("```"))
        .unwrap_or(trimmed);
    let without_suffix = without_prefix
        .strip_suffix("```")
        .unwrap_or(without_prefix);
    without_suffix.trim().to_string()
}

fn deduplicate(candidates: Vec<Candidate>) -> Vec<Candidate> {
    let mut seen = std::collections::HashSet::new();
    let mut result = vec![];

    for c in candidates {
        let key = c.statement.to_lowercase();
        if seen.insert(key) {
            result.push(c);
        }
    }

    result
}

// ---------------------------------------------------------------------------
// JSON deserialization types
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
struct RawCandidates {
    candidates: Vec<RawCandidate>,
}

#[derive(Debug, serde::Deserialize)]
struct RawCandidate {
    #[serde(rename = "type")]
    candidate_type: String,
    statement: String,
    #[serde(default)]
    confidence: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    evidence: String,
    #[serde(default)]
    actor: Option<String>,
    #[serde(default)]
    preconditions: Option<Vec<String>>,
    #[serde(default)]
    postconditions: Option<Vec<String>>,
    #[serde(default)]
    reasoning: String,
}

// ---------------------------------------------------------------------------
// Vocabulary classification
// ---------------------------------------------------------------------------

/// SLM-classified term with its bucket assignment.
#[derive(Debug, Clone)]
pub struct ClassifiedTerm {
    pub term: String,
    pub count: usize,
    pub files: Vec<String>,
    pub bucket: TermBucket,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TermBucket {
    /// Obvious domain term — auto-approve
    Domain,
    /// Obvious noise — auto-reject
    Noise,
    /// Borderline — needs human review
    Review,
}

/// Result of SLM term classification.
pub struct ClassifiedTerms {
    pub domain: Vec<ClassifiedTerm>,
    pub noise: Vec<ClassifiedTerm>,
    pub review: Vec<ClassifiedTerm>,
}

impl SlmInterpreter {
    /// Classify extracted terms into domain / noise / review buckets.
    /// Human only reviews the borderline cases.
    pub fn classify_terms(
        &self,
        terms: &[crate::derive::scanner::TermCandidate],
    ) -> Result<ClassifiedTerms, InterpreterError> {
        // Batch terms into chunks that fit the context window
        // ~50 terms per batch at ~80 chars each ≈ 1000 tokens
        const BATCH_SIZE: usize = 50;

        let mut all_classified = vec![];

        for batch in terms.chunks(BATCH_SIZE) {
            let term_list: Vec<String> = batch
                .iter()
                .map(|t| format!("{} ({}x, {} files)", t.term, t.count, t.files.len()))
                .collect();

            let prompt = format!(
                r#"<|im_start|>system
You classify terms extracted from a codebase as domain vocabulary or technical noise.
Return only valid JSON. No explanation.
<|im_end|>
<|im_start|>user
Classify each term as "domain" (business/domain concept), "noise" (technical/framework term), or "review" (uncertain — needs human judgment).

TERMS:
{}

Return JSON only:
{{
  "classifications": [
    {{"term": "string", "bucket": "domain|noise|review"}}
  ]
}}
<|im_end|>
<|im_start|>assistant
"#,
                term_list.join("\n")
            );

            match self.deriver.complete_raw(&prompt) {
                Ok(response) => {
                    let cleaned = strip_markdown_fences(&response);
                    if let Ok(result) = serde_json::from_str::<RawClassification>(&cleaned) {
                        for rc in result.classifications {
                            // Find the original term candidate
                            if let Some(orig) = batch.iter().find(|t| t.term == rc.term) {
                                let bucket = match rc.bucket.as_str() {
                                    "domain" => TermBucket::Domain,
                                    "noise" => TermBucket::Noise,
                                    _ => TermBucket::Review,
                                };
                                all_classified.push(ClassifiedTerm {
                                    term: orig.term.clone(),
                                    count: orig.count,
                                    files: orig.files.clone(),
                                    bucket,
                                });
                            }
                        }
                    }
                    // Terms not returned by SLM go to review
                    for t in batch {
                        if !all_classified.iter().any(|c| c.term == t.term) {
                            all_classified.push(ClassifiedTerm {
                                term: t.term.clone(),
                                count: t.count,
                                files: t.files.clone(),
                                bucket: TermBucket::Review,
                            });
                        }
                    }
                }
                Err(_) => {
                    // SLM failed for this batch — all go to human review
                    for t in batch {
                        all_classified.push(ClassifiedTerm {
                            term: t.term.clone(),
                            count: t.count,
                            files: t.files.clone(),
                            bucket: TermBucket::Review,
                        });
                    }
                }
            }
        }

        let mut result = ClassifiedTerms {
            domain: vec![],
            noise: vec![],
            review: vec![],
        };

        for ct in all_classified {
            match ct.bucket {
                TermBucket::Domain => result.domain.push(ct),
                TermBucket::Noise => result.noise.push(ct),
                TermBucket::Review => result.review.push(ct),
            }
        }

        Ok(result)
    }
}

#[derive(Debug, serde::Deserialize)]
struct RawClassification {
    classifications: Vec<RawClassifiedTerm>,
}

#[derive(Debug, serde::Deserialize)]
struct RawClassifiedTerm {
    term: String,
    bucket: String,
}

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum InterpreterError {
    ModelLoad(String),
    Inference(String),
    Parse(String),
}

impl std::fmt::Display for InterpreterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InterpreterError::ModelLoad(s) => write!(f, "model load: {s}"),
            InterpreterError::Inference(s) => write!(f, "inference: {s}"),
            InterpreterError::Parse(s) => write!(f, "parse: {s}"),
        }
    }
}
