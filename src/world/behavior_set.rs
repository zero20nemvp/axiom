use serde::{Deserialize, Serialize};

use crate::world::axiom_set::AxiomSet;
use crate::world::cascade::CascadeGraph;

/// A behavior — a transition between axiom states.
/// What the system does, not just what it is.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Behavior {
    pub id: String,
    pub name: String,
    pub actor: String,
    pub trigger: String,
    /// Axiom statements that must be true before execution.
    pub preconditions: Vec<String>,
    /// Axiom statements that become true after execution.
    pub postconditions: Vec<String>,
    /// Axiom statements that must not be violated during execution.
    pub constraints: Vec<String>,
    /// Description of world state after execution.
    pub outcome: String,
}

/// Why a behavior is blocked.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Blockage {
    pub behavior_id: String,
    pub reason: BlockageReason,
    pub axiom: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockageReason {
    /// A required precondition axiom is not active.
    MissingPrecondition,
    /// A constraint axiom would be violated.
    ConstraintViolation,
    /// A postcondition is inconsistent with the cascade graph.
    CascadeInconsistency,
}

/// The transition engine. Behaviors declared against the DomainModel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehaviorSet {
    pub behaviors: Vec<Behavior>,
}

impl BehaviorSet {
    pub fn new() -> Self {
        Self {
            behaviors: vec![],
        }
    }

    /// Build a BehaviorSet from behavior axioms in the AxiomSet.
    pub fn from_axiom_set(axiom_set: &AxiomSet) -> Self {
        let mut set = Self::new();

        for axiom in &axiom_set.active {
            if axiom.block_type != "behavior" {
                continue;
            }

            set.behaviors.push(Behavior {
                id: axiom.axiom_id.clone(),
                name: axiom.statement.clone(),
                actor: String::new(), // Not available from ActiveAxiom alone
                trigger: String::new(),
                preconditions: axiom.preconditions.clone().unwrap_or_default(),
                postconditions: axiom.postconditions.clone().unwrap_or_default(),
                constraints: vec![],
                outcome: String::new(),
            });
        }

        set
    }

    /// Declare a new behavior.
    pub fn declare(&mut self, behavior: Behavior) {
        self.behaviors.push(behavior);
    }

    /// Check if a behavior is executable given the current axiom set.
    /// Returns Ok(()) if executable, Err(blockages) if not.
    pub fn executable(
        &self,
        behavior_id: &str,
        axiom_set: &AxiomSet,
        cascade: &CascadeGraph,
    ) -> Result<(), Vec<Blockage>> {
        let behavior = match self.behaviors.iter().find(|b| b.id == behavior_id) {
            Some(b) => b,
            None => return Err(vec![]),
        };

        let mut blockages = vec![];
        let active_statements: Vec<&str> =
            axiom_set.active.iter().map(|a| a.statement.as_str()).collect();

        // 1. All precondition axioms must exist in the current AxiomSet
        for pre in &behavior.preconditions {
            if !active_statements.iter().any(|s| s.contains(pre.as_str())) {
                blockages.push(Blockage {
                    behavior_id: behavior_id.to_string(),
                    reason: BlockageReason::MissingPrecondition,
                    axiom: pre.clone(),
                });
            }
        }

        // 2. No constraint axioms violated
        for constraint in &behavior.constraints {
            // A constraint is violated if its negation is active
            // (simplified: check if any active axiom contradicts it)
            // For now, constraints are checked as "must exist"
            if !active_statements.iter().any(|s| s.contains(constraint.as_str())) {
                blockages.push(Blockage {
                    behavior_id: behavior_id.to_string(),
                    reason: BlockageReason::ConstraintViolation,
                    axiom: constraint.clone(),
                });
            }
        }

        // 3. All postcondition axioms must be consistent with the CascadeGraph
        let cycles = cascade.detect_cycles();
        if !cycles.is_empty() {
            blockages.push(Blockage {
                behavior_id: behavior_id.to_string(),
                reason: BlockageReason::CascadeInconsistency,
                axiom: format!("cycle detected: {}", cycles.join(" → ")),
            });
        }

        if blockages.is_empty() {
            Ok(())
        } else {
            Err(blockages)
        }
    }

    /// Execute a behavior: apply its postconditions to the axiom set.
    /// Returns the list of new axiom statements added.
    /// Fails if the behavior is not executable.
    pub fn execute(
        &self,
        behavior_id: &str,
        axiom_set: &mut AxiomSet,
        cascade: &CascadeGraph,
    ) -> Result<Vec<String>, Vec<Blockage>> {
        self.executable(behavior_id, axiom_set, cascade)?;

        let behavior = self.behaviors.iter().find(|b| b.id == behavior_id).unwrap();
        let mut added = vec![];

        for post in &behavior.postconditions {
            let axiom_id = format!("BHV-{}-{:05}", behavior_id, axiom_set.active.len());
            axiom_set.declare(
                axiom_id,
                post.clone(),
                chrono::Utc::now(),
                behavior.actor.clone(),
            );
            added.push(post.clone());
        }

        Ok(added)
    }

    /// All behaviors that are currently executable given the axiom set.
    pub fn behaviors_available_in(
        &self,
        axiom_set: &AxiomSet,
        cascade: &CascadeGraph,
    ) -> Vec<&Behavior> {
        self.behaviors
            .iter()
            .filter(|b| self.executable(&b.id, axiom_set, cascade).is_ok())
            .collect()
    }

    /// All behaviors that are currently blocked, with their blockage reasons.
    pub fn behaviors_blocked_in(
        &self,
        axiom_set: &AxiomSet,
        cascade: &CascadeGraph,
    ) -> Vec<(&Behavior, Vec<Blockage>)> {
        self.behaviors
            .iter()
            .filter_map(|b| {
                match self.executable(&b.id, axiom_set, cascade) {
                    Err(blockages) if !blockages.is_empty() => Some((b, blockages)),
                    _ => None,
                }
            })
            .collect()
    }

    /// Execute a sequence of behaviors in order.
    /// Stops at the first blocked behavior.
    pub fn sequence(
        &self,
        behavior_ids: &[&str],
        axiom_set: &mut AxiomSet,
        cascade: &CascadeGraph,
    ) -> Result<Vec<String>, (String, Vec<Blockage>)> {
        let mut all_added = vec![];

        for &id in behavior_ids {
            match self.execute(id, axiom_set, cascade) {
                Ok(added) => all_added.extend(added),
                Err(blockages) => return Err((id.to_string(), blockages)),
            }
        }

        Ok(all_added)
    }
}
