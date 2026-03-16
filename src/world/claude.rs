use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::world::axiom_set::AxiomSet;
use crate::world::scanner::Anomaly;

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxiomCandidate {
    /// Proposed axiom statement.
    pub statement: String,
    /// Proposed block type: truth, decision, behavior, unknown.
    pub candidate_type: String,
    /// Why this candidate was proposed — ties back to the anomaly.
    pub rationale: String,
    /// How confident the model is: high, medium, low.
    pub confidence: String,
    /// Which anomaly triggered this candidate.
    pub source_anomaly: String,
    /// For behaviors: proposed preconditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub preconditions: Vec<String>,
    /// For behaviors: proposed postconditions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub postconditions: Vec<String>,
}

/// JSON schema for structured output validation.
const CANDIDATE_SCHEMA: &str = r#"{
  "type": "object",
  "properties": {
    "candidates": {
      "type": "array",
      "items": {
        "type": "object",
        "properties": {
          "statement": { "type": "string" },
          "candidate_type": { "type": "string", "enum": ["truth", "decision", "behavior", "unknown"] },
          "rationale": { "type": "string" },
          "confidence": { "type": "string", "enum": ["high", "medium", "low"] },
          "source_anomaly": { "type": "string" },
          "preconditions": { "type": "array", "items": { "type": "string" } },
          "postconditions": { "type": "array", "items": { "type": "string" } }
        },
        "required": ["statement", "candidate_type", "rationale", "confidence", "source_anomaly"]
      }
    }
  },
  "required": ["candidates"]
}"#;

// ---------------------------------------------------------------------------
// Interpreter
// ---------------------------------------------------------------------------

/// Interprets structural anomalies using the Claude Code CLI.
/// Shells out to `claude --print` with structured JSON output.
/// Uses the user's existing Claude subscription — no API key needed.
pub fn interpret(
    anomalies: &[Anomaly],
    axiom_set: &AxiomSet,
) -> Result<Vec<AxiomCandidate>, InterpreterError> {
    if anomalies.is_empty() {
        return Ok(vec![]);
    }

    // Check claude CLI is available
    which_claude()?;

    let prompt = build_prompt(anomalies, axiom_set);
    let response = call_claude_cli(&prompt)?;
    parse_response(&response)
}

// ---------------------------------------------------------------------------
// CLI detection
// ---------------------------------------------------------------------------

fn which_claude() -> Result<(), InterpreterError> {
    let output = Command::new("which")
        .arg("claude")
        .output()
        .map_err(|e| InterpreterError::NoCli(format!("failed to run 'which claude': {e}")))?;

    if !output.status.success() {
        return Err(InterpreterError::NoCli(
            "claude CLI not found — install Claude Code to enable interpretation".into(),
        ));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Prompt
// ---------------------------------------------------------------------------

fn build_prompt(anomalies: &[Anomaly], axiom_set: &AxiomSet) -> String {
    let axiom_context = axiom_set.to_prompt_format();

    let anomaly_text: String = anomalies
        .iter()
        .enumerate()
        .map(|(i, a)| {
            format!(
                "{}. [{:?}] severity={:?}\n   axioms: {}\n   evidence: {}",
                i + 1,
                a.anomaly_type,
                a.severity,
                a.affected_axioms.join(", "),
                a.evidence,
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");

    format!(
        r#"You are a domain model analyst for a digital twin system.

You are given:
1. An axiom set — human-declared ground truth about a system (truths, decisions, behaviors, unknowns)
2. Structural anomalies — mechanical analysis found these irregularities in the axiom graph

Your job: interpret each anomaly and propose axiom candidates that would resolve the gap. Only propose axioms that are genuinely implied by the existing declarations. Do not invent requirements.

For each anomaly, decide:
- Is this a real gap (missing axiom) or an intentional terminal state?
- If it's a gap, what axiom would close it?
- What type should it be (truth, decision, behavior, unknown)?
- If proposing a behavior, include preconditions and postconditions

Skip anomalies that are clearly intentional (e.g. a final output state that nothing consumes is expected, not a gap).

AXIOM SET:
{axiom_context}

STRUCTURAL ANOMALIES:
{anomaly_text}

Return your response as the structured JSON object matching the required schema."#
    )
}

// ---------------------------------------------------------------------------
// CLI call
// ---------------------------------------------------------------------------

fn call_claude_cli(prompt: &str) -> Result<String, InterpreterError> {
    let output = Command::new("claude")
        .arg("--print")
        .arg("--output-format")
        .arg("json")
        .arg("--json-schema")
        .arg(CANDIDATE_SCHEMA)
        .arg("--model")
        .arg("sonnet")
        .arg("--no-session-persistence")
        .arg(prompt)
        .output()
        .map_err(|e| InterpreterError::Cli(format!("failed to run claude: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(InterpreterError::Cli(format!(
            "claude exited with {}: {}",
            output.status,
            stderr.trim()
        )));
    }

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();

    // --output-format json wraps in {"type":"result","result":"..."}
    // Extract the inner result text
    if let Ok(wrapper) = serde_json::from_str::<serde_json::Value>(&stdout) {
        if let Some(result) = wrapper.get("result").and_then(|r| r.as_str()) {
            return Ok(result.to_string());
        }
    }

    // Fallback: try using stdout directly
    Ok(stdout)
}

// ---------------------------------------------------------------------------
// Response parsing
// ---------------------------------------------------------------------------

fn parse_response(response: &str) -> Result<Vec<AxiomCandidate>, InterpreterError> {
    let cleaned = response
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let wrapper: CandidatesWrapper = serde_json::from_str(cleaned).map_err(|e| {
        let preview = if cleaned.len() > 300 {
            &cleaned[..300]
        } else {
            cleaned
        };
        InterpreterError::Parse(format!("invalid JSON: {e}\nResponse: {preview}"))
    })?;

    Ok(wrapper.candidates)
}

#[derive(Deserialize)]
struct CandidatesWrapper {
    candidates: Vec<AxiomCandidate>,
}

// ---------------------------------------------------------------------------
// Error
// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum InterpreterError {
    NoCli(String),
    Cli(String),
    Parse(String),
}

impl std::fmt::Display for InterpreterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InterpreterError::NoCli(s) => write!(f, "{s}"),
            InterpreterError::Cli(s) => write!(f, "claude cli: {s}"),
            InterpreterError::Parse(s) => write!(f, "parse: {s}"),
        }
    }
}
