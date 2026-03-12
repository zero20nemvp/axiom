pub mod candidate;
pub mod chunker;
pub mod drift;
pub mod pattern_anchors;
pub mod review;
pub mod scanner;
pub mod slm_interpreter;

use std::path::Path;

use crate::chain::Chain;
use crate::world::World;

/// Result of a derive session.
pub struct DeriveSession {
    pub source_path: String,
    pub candidates_found: usize,
    pub candidates_declared: usize,
    pub candidates_rejected: usize,
    pub candidates_skipped: usize,
    pub drift_found: usize,
}

/// Which phase of derivation to run.
pub enum DerivePhase {
    /// Phase 1 — no glossary filter, bootstrap vocabulary
    Vocabulary,
    /// Phase 2 — SLM-primary axiom derivation with glossary filter
    Axioms,
}

/// Options controlling derive behavior.
pub struct DeriveOptions {
    /// Automatically declare HIGH confidence candidates without review.
    pub auto_high: bool,
}

impl Default for DeriveOptions {
    fn default() -> Self {
        Self { auto_high: false }
    }
}

/// Run the derive pipeline.
///
/// Phase 1 (Vocabulary): scan → extract terms → human reviews → glossary bootstrapped
/// Phase 2 (Axioms):     anchors → chunk → SLM interprets → human reviews → world rebuilds → drift detects
pub fn run(
    source_path: &Path,
    chain_dir: &Path,
    phase: DerivePhase,
    declared_by: &str,
    signature: &str,
    options: DeriveOptions,
) -> Result<DeriveSession, DeriveError> {
    let mut chain = Chain::open(chain_dir).map_err(DeriveError::Chain)?;

    if chain.is_empty() {
        return Err(DeriveError::NoChain);
    }

    match phase {
        DerivePhase::Vocabulary => run_vocabulary(source_path, &mut chain, declared_by, signature),
        DerivePhase::Axioms => run_axioms(source_path, chain_dir, &mut chain, declared_by, signature, options),
    }
}

// ---------------------------------------------------------------------------
// Phase 1 — Vocabulary Bootstrap
// ---------------------------------------------------------------------------

fn run_vocabulary(
    source_path: &Path,
    chain: &mut Chain,
    declared_by: &str,
    signature: &str,
) -> Result<DeriveSession, DeriveError> {
    println!("scanning {} for domain terms...", source_path.display());
    let terms = scanner::extract_terms(source_path)
        .map_err(|e| DeriveError::Scan(format!("{e}")))?;

    println!("  {} term candidates found", terms.len());

    // Filter to reasonable candidates (appear in multiple files)
    let filtered: Vec<_> = terms.into_iter().filter(|t| t.count >= 2).collect();

    println!(
        "  {} candidates after filtering (appear 2+ times)",
        filtered.len()
    );

    // SLM pre-classifies terms into domain / noise / review buckets.
    // Human only reviews the borderline cases.
    println!("  loading interpreter for term classification...");
    let classified = match slm_interpreter::SlmInterpreter::new() {
        Ok(interpreter) => {
            println!("  classifying terms...");
            match interpreter.classify_terms(&filtered) {
                Ok(c) => {
                    println!(
                        "  SLM classified: {} domain, {} noise, {} review\n",
                        c.domain.len(),
                        c.noise.len(),
                        c.review.len()
                    );
                    Some(c)
                }
                Err(e) => {
                    eprintln!("  warning: classification failed ({e}), falling back to full review");
                    None
                }
            }
        }
        Err(e) => {
            eprintln!("  warning: could not load interpreter ({e}), falling back to full review");
            None
        }
    };

    let mut session = match classified {
        Some(c) => review::vocabulary_session_classified(c, chain, declared_by, signature)?,
        None => {
            // Fallback: convert to TermCandidates for the old review path
            review::vocabulary_session(filtered, chain, declared_by, signature)?
        }
    };

    session.source_path = source_path.display().to_string();
    Ok(session)
}

// ---------------------------------------------------------------------------
// Phase 2 — SLM-Primary Axiom Derivation
// ---------------------------------------------------------------------------

fn run_axioms(
    source_path: &Path,
    chain_dir: &Path,
    chain: &mut Chain,
    declared_by: &str,
    signature: &str,
    options: DeriveOptions,
) -> Result<DeriveSession, DeriveError> {
    // Load existing world for glossary
    let world_path = chain_dir.join("world.json");
    if !world_path.exists() {
        println!("building world for glossary...");
        World::build(chain_dir)
            .map_err(|e| DeriveError::World(format!("world build failed: {e}")))?;
    }

    let world_content =
        std::fs::read_to_string(&world_path).map_err(DeriveError::Io)?;
    let world: World = serde_json::from_str(&world_content)
        .map_err(|e| DeriveError::World(format!("invalid world.json: {e}")))?;

    let glossary = &world.glossary;
    println!("glossary loaded: {} terms", glossary.len());

    // Layer 1: Pattern matching — extract structural anchors (HIGH confidence only)
    println!("extracting structural anchors...");
    let anchors = pattern_anchors::extract_anchors(source_path)
        .map_err(|e| DeriveError::Scan(format!("anchors: {e}")))?;
    println!("  {} anchors found", anchors.len());

    // Chunk codebase for SLM context windows
    println!("chunking codebase...");
    let chunks = chunker::chunk_codebase(source_path, glossary)
        .map_err(|e| DeriveError::Scan(format!("chunking: {e}")))?;
    println!("  {} chunks prepared", chunks.len());

    // Layer 2: SLM interprets chunks with anchors as context
    println!("loading interpreter...");
    let interpreter = slm_interpreter::SlmInterpreter::new()
        .map_err(|e| DeriveError::Slm(format!("{e}")))?;

    println!("interpreting...");
    let candidates = interpreter
        .interpret(chunks, &anchors, glossary)
        .map_err(|e| DeriveError::Slm(format!("{e}")))?;

    println!("  {} candidates found\n", candidates.len());

    let total_found = candidates.len();

    // --auto-high: declare HIGH confidence without review
    let mut auto_declared = 0;
    let review_candidates = if options.auto_high {
        let (high, rest): (Vec<_>, Vec<_>) = candidates
            .into_iter()
            .partition(|c| c.confidence == candidate::Confidence::High);

        if !high.is_empty() {
            println!(
                "auto-declaring {} high confidence candidates...",
                high.len()
            );
            for c in &high {
                c.commit_to_chain(chain, declared_by, signature, None)
                    .map_err(DeriveError::Chain)?;
                let axiom_id = chain
                    .head()
                    .map(|b| b.axiom_id().to_string())
                    .unwrap_or_default();
                println!("  ✓ {axiom_id} [{}] {}", c.candidate_type, c.statement);
            }
            auto_declared = high.len();
            println!("  {} remaining for review\n", rest.len());
        }
        rest
    } else {
        candidates
    };

    // Interactive review for remaining candidates
    let mut session =
        review::axiom_session(review_candidates, chain, declared_by, signature)?;
    session.candidates_found = total_found;
    session.candidates_declared += auto_declared;

    // Rebuild world after declarations
    if session.candidates_declared > 0 {
        println!("\nrebuilding world...");
        let new_world = World::build(chain_dir)
            .map_err(|e| DeriveError::World(format!("world rebuild failed: {e}")))?;

        println!(
            "  AxiomSet:     {} active axioms (+{})",
            new_world.axiom_set.active.len(),
            session.candidates_declared
        );
        println!("  CascadeGraph: rebuilt");
        println!("  DomainModel:  regenerated");
        println!("  BehaviorSet:  revalidated");

        // Run drift detection
        println!("\ndrift detection:");
        let drifts = drift::detect(
            &new_world.axiom_set.active,
            &new_world.glossary,
            source_path,
        )
        .map_err(|e| DeriveError::Drift(format!("{e}")))?;

        if drifts.is_empty() {
            println!("  no inconsistencies found");
        } else {
            println!("  {} inconsistencies found\n", drifts.len());
            for d in &drifts {
                println!("  DRIFT: {} — {}", d.axiom_id, d.statement);
                println!("    declared:    {}", d.declared);
                println!("    implemented: {}", d.implemented);
                println!();
            }
        }

        session.drift_found = drifts.len();
    }

    session.source_path = source_path.display().to_string();
    Ok(session)
}

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum DeriveError {
    NoChain,
    Scan(String),
    Slm(String),
    Chain(crate::AxiomError),
    Io(std::io::Error),
    World(String),
    Drift(String),
}

impl std::fmt::Display for DeriveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeriveError::NoChain => {
                write!(f, "chain not initialized — run `axiom init` first")
            }
            DeriveError::Scan(s) => write!(f, "scan: {s}"),
            DeriveError::Slm(s) => write!(f, "slm: {s}"),
            DeriveError::Chain(e) => write!(f, "chain: {e}"),
            DeriveError::Io(e) => write!(f, "io: {e}"),
            DeriveError::World(s) => write!(f, "world: {s}"),
            DeriveError::Drift(s) => write!(f, "drift: {s}"),
        }
    }
}
