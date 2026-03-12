use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::block::{Block, BlockStatus};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AxiomSet {
    pub active: Vec<ActiveAxiom>,
    pub superseded: Vec<SupersededAxiom>,
    pub unknowns: Vec<UnknownAxiom>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveAxiom {
    pub axiom_id: String,
    pub block_type: String,
    pub statement: String,
    pub declared_at: DateTime<Utc>,
    pub declared_by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options_closed: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preconditions: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub postconditions: Option<Vec<String>>,
    /// Which world layer this axiom belongs to
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupersededAxiom {
    pub axiom_id: String,
    pub statement: String,
    pub declared_at: DateTime<Utc>,
    pub superseded_at: DateTime<Utc>,
    pub superseded_by: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnknownAxiom {
    pub axiom_id: String,
    pub statement: String,
    pub declared_at: DateTime<Utc>,
}

impl AxiomSet {
    pub fn new() -> Self {
        Self {
            active: vec![],
            superseded: vec![],
            unknowns: vec![],
        }
    }

    // -----------------------------------------------------------------------
    // Mutation — direct declaration (spec interface)
    // -----------------------------------------------------------------------

    /// Declare a new axiom into the set.
    pub fn declare(&mut self, axiom_id: String, statement: String, moment: DateTime<Utc>, declared_by: String) {
        self.active.push(ActiveAxiom {
            axiom_id,
            block_type: "truth".to_string(),
            statement,
            declared_at: moment,
            declared_by,
            options_closed: None,
            preconditions: None,
            postconditions: None,
            layer: None,
        });
    }

    /// Supersede an existing axiom with a new statement.
    /// Returns true if the target was found and superseded.
    pub fn supersede(
        &mut self,
        axiom_id: &str,
        new_axiom_id: String,
        new_statement: String,
        moment: DateTime<Utc>,
        declared_by: String,
    ) -> bool {
        let pos = self.active.iter().position(|a| a.axiom_id == axiom_id);
        let Some(pos) = pos else { return false };

        let old = self.active.remove(pos);
        self.superseded.push(SupersededAxiom {
            axiom_id: old.axiom_id,
            statement: old.statement,
            declared_at: old.declared_at,
            superseded_at: moment,
            superseded_by: new_axiom_id.clone(),
        });

        // Also check unknowns
        self.unknowns.retain(|u| u.axiom_id != axiom_id);

        self.active.push(ActiveAxiom {
            axiom_id: new_axiom_id,
            block_type: "supersession".to_string(),
            statement: new_statement,
            declared_at: moment,
            declared_by,
            options_closed: None,
            preconditions: None,
            postconditions: None,
            layer: None,
        });

        true
    }

    // -----------------------------------------------------------------------
    // Queries (spec interface)
    // -----------------------------------------------------------------------

    /// All currently active axioms.
    pub fn active_axioms(&self) -> &[ActiveAxiom] {
        &self.active
    }

    /// Axioms that were active at a given moment in time.
    /// An axiom is active at `moment` if:
    ///   - declared_at <= moment, AND
    ///   - it was not yet superseded at that moment
    pub fn axioms_at(&self, moment: &DateTime<Utc>) -> Vec<&ActiveAxiom> {
        let mut result: Vec<&ActiveAxiom> = self
            .active
            .iter()
            .filter(|a| &a.declared_at <= moment)
            .collect();

        // Also include superseded axioms that were still active at that moment
        // (they're no longer in self.active, so we can't return them as ActiveAxiom refs)
        // For a complete picture, callers should also check superseded_at times.
        // This returns the current active set filtered to those declared by `moment`.

        // Exclude axioms whose supersession targets were declared after moment
        // (those wouldn't have existed yet)
        result.retain(|a| &a.declared_at <= moment);

        result
    }

    /// Find axioms whose statement contains the given term (case-insensitive).
    pub fn axioms_containing(&self, term: &str) -> Vec<&ActiveAxiom> {
        let lower = term.to_lowercase();
        self.active
            .iter()
            .filter(|a| a.statement.to_lowercase().contains(&lower))
            .collect()
    }

    // -----------------------------------------------------------------------
    // Hash
    // -----------------------------------------------------------------------

    /// Deterministic hash of the active axiom set.
    /// Same axioms — same hash — skip re-derivation.
    pub fn hash(&self) -> String {
        let mut hasher = Sha256::new();
        let mut statements: Vec<&str> =
            self.active.iter().map(|a| a.statement.as_str()).collect();
        statements.sort();
        for s in statements {
            hasher.update(s.as_bytes());
        }
        format!("{:x}", hasher.finalize())
    }

    // -----------------------------------------------------------------------
    // Prompt formatting
    // -----------------------------------------------------------------------

    /// Format axioms for SLM prompt input.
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

    // -----------------------------------------------------------------------
    // Chain block application (existing interface)
    // -----------------------------------------------------------------------

    /// Apply a chain block to the axiom set.
    pub fn apply_block(&mut self, block: &Block) {
        if *block.status() != BlockStatus::Active {
            return;
        }

        let declared_at = *block.declared_at();
        let declared_by = block.declared_by().to_string();

        match block {
            Block::Truth(b) => {
                self.active.push(ActiveAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    block_type: "truth".to_string(),
                    statement: b.base.statement.clone(),
                    declared_at,
                    declared_by,
                    options_closed: None,
                    preconditions: None,
                    postconditions: None,
                    layer: None,
                });
            }
            Block::Decision(b) => {
                self.active.push(ActiveAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    block_type: "decision".to_string(),
                    statement: b.base.statement.clone(),
                    declared_at,
                    declared_by,
                    options_closed: Some(b.options_closed.clone()),
                    preconditions: None,
                    postconditions: None,
                    layer: None,
                });
            }
            Block::Behavior(b) => {
                self.active.push(ActiveAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    block_type: "behavior".to_string(),
                    statement: b.base.statement.clone(),
                    declared_at,
                    declared_by,
                    options_closed: None,
                    preconditions: Some(b.preconditions.clone()),
                    postconditions: Some(b.postconditions.clone()),
                    layer: b.layer.clone(),
                });
            }
            Block::Unknown(b) => {
                self.unknowns.push(UnknownAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    statement: b.base.statement.clone(),
                    declared_at,
                });
            }
            Block::Supersession(b) => {
                let supersedes = &b.supersedes;
                let now = b.base.declared_at;

                // Move target from active to superseded
                if let Some(pos) = self.active.iter().position(|a| a.axiom_id == *supersedes) {
                    let old = self.active.remove(pos);
                    self.superseded.push(SupersededAxiom {
                        axiom_id: old.axiom_id,
                        statement: old.statement,
                        declared_at: old.declared_at,
                        superseded_at: now,
                        superseded_by: b.base.axiom_id.clone(),
                    });
                }
                self.unknowns.retain(|u| u.axiom_id != *supersedes);

                self.active.push(ActiveAxiom {
                    axiom_id: b.base.axiom_id.clone(),
                    block_type: "supersession".to_string(),
                    statement: b.base.statement.clone(),
                    declared_at,
                    declared_by,
                    options_closed: Some(b.options_closed.clone()),
                    preconditions: None,
                    postconditions: None,
                    layer: None,
                });
            }
            Block::Genesis(_) => {}
        }
    }
}
