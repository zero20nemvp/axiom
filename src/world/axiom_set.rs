use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::block::{Block, BlockStatus};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxiomSet {
    pub active: Vec<ActiveAxiom>,
    pub superseded: Vec<String>,
    pub unknowns: Vec<UnknownAxiom>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveAxiom {
    pub axiom_id: String,
    pub block_type: String,
    pub statement: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options_closed: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preconditions: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postconditions: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnknownAxiom {
    pub axiom_id: String,
    pub statement: String,
}

impl AxiomSet {
    pub fn new() -> Self {
        Self {
            active: vec![],
            superseded: vec![],
            unknowns: vec![],
        }
    }

    /// Deterministic hash of the active axiom set.
    /// Same axioms — same hash — skip re-derivation.
    pub fn hash(&self) -> String {
        let mut hasher = Sha256::new();
        // Sort for determinism — insertion order must not affect hash
        let mut statements: Vec<&str> =
            self.active.iter().map(|a| a.statement.as_str()).collect();
        statements.sort();
        for s in statements {
            hasher.update(s.as_bytes());
        }
        format!("{:x}", hasher.finalize())
    }

    /// Format axioms for SLM prompt input.
    /// Clean, numbered, type-labelled.
    pub fn to_prompt_format(&self) -> String {
        let mut lines = vec![];

        for (i, axiom) in self.active.iter().enumerate() {
            let label = match axiom.block_type.as_str() {
                "truth" => "TRUTH",
                "decision" => "DECISION",
                "behavior" => "BEHAVIOR",
                "supersession" => "TRUTH",
                _ => "TRUTH",
            };
            lines.push(format!(
                "{}. [{}] {}",
                i + 1,
                label,
                axiom.statement
            ));

            if let Some(closed) = &axiom.options_closed {
                lines.push(format!("   closed: {}", closed.join(", ")));
            }
            if let Some(pre) = &axiom.preconditions {
                lines.push(format!("   requires: {}", pre.join(", ")));
            }
            if let Some(post) = &axiom.postconditions {
                lines.push(format!("   produces: {}", post.join(", ")));
            }
        }

        if !self.unknowns.is_empty() {
            lines.push(String::new());
            lines.push(String::from(
                "OPEN UNKNOWNS (generate typed placeholders):",
            ));
            for u in &self.unknowns {
                lines.push(format!("- {}", u.statement));
            }
        }

        lines.join("\n")
    }

    /// Apply a chain block to the axiom set.
    pub fn apply_block(&mut self, block: &Block) {
        // Skip non-active blocks
        if *block.status() != BlockStatus::Active {
            return;
        }

        match block {
            Block::Truth(b) => {
                self.active.push(ActiveAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    block_type: "truth".to_string(),
                    statement: b.base.statement.clone(),
                    options_closed: None,
                    preconditions: None,
                    postconditions: None,
                });
            }
            Block::Decision(b) => {
                self.active.push(ActiveAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    block_type: "decision".to_string(),
                    statement: b.base.statement.clone(),
                    options_closed: Some(b.options_closed.clone()),
                    preconditions: None,
                    postconditions: None,
                });
            }
            Block::Behavior(b) => {
                self.active.push(ActiveAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    block_type: "behavior".to_string(),
                    statement: b.base.statement.clone(),
                    options_closed: None,
                    preconditions: Some(b.preconditions.clone()),
                    postconditions: Some(b.postconditions.clone()),
                });
            }
            Block::Unknown(b) => {
                self.unknowns.push(UnknownAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    statement: b.base.statement.clone(),
                });
            }
            Block::Supersession(b) => {
                // Remove the superseded axiom from active set
                let supersedes = &b.supersedes;
                self.active.retain(|a| a.axiom_id != *supersedes);
                self.superseded.push(supersedes.clone());
                self.unknowns.retain(|u| u.axiom_id != *supersedes);

                // Add the new truth
                self.active.push(ActiveAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    block_type: "supersession".to_string(),
                    statement: b.base.statement.clone(),
                    options_closed: Some(b.options_closed.clone()),
                    preconditions: None,
                    postconditions: None,
                });
            }
            Block::Genesis(_) => {}
        }
    }
}
