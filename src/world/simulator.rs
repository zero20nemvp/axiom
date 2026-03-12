use serde::{Deserialize, Serialize};

use crate::world::axiom_set::AxiomSet;
use crate::world::behavior_set::BehaviorSet;
use crate::world::cascade::CascadeGraph;
/// The delta — everything that changed during a simulation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimulationDelta {
    pub axioms_flipped: Vec<String>,
    pub axioms_violated: Vec<String>,
    pub axioms_added: Vec<String>,
    pub nodes_affected: Vec<String>,
    pub layers_touched: Vec<String>,
    pub behaviors_blocked: Vec<String>,
    pub behaviors_enabled: Vec<String>,
    pub possibilities_opened: Vec<String>,
    pub possibilities_closed: Vec<String>,
}

impl SimulationDelta {
    fn empty() -> Self {
        Self {
            axioms_flipped: vec![],
            axioms_violated: vec![],
            axioms_added: vec![],
            nodes_affected: vec![],
            layers_touched: vec![],
            behaviors_blocked: vec![],
            behaviors_enabled: vec![],
            possibilities_opened: vec![],
            possibilities_closed: vec![],
        }
    }
}

/// The sandbox — prediction, resilience, exploration.
///
/// Never touches the declared world during simulation. The sandbox is a
/// completely independent deep copy that can be mutated, broken, explored.
/// The declared world waits unchanged until commit or discard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Simulator {
    /// The immutable declared world — never touched during simulation.
    declared_axiom_set: AxiomSet,
    declared_cascade: CascadeGraph,
    declared_behaviors: BehaviorSet,

    /// The sandbox — deep copy that absorbs all hypothetical changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    sandbox_axiom_set: Option<AxiomSet>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sandbox_cascade: Option<CascadeGraph>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sandbox_behaviors: Option<BehaviorSet>,

    /// Accumulated delta tracking all changes.
    #[serde(skip_serializing_if = "Option::is_none")]
    current_delta: Option<SimulationDelta>,
}

impl Simulator {
    /// Create a new simulator from the declared world state.
    pub fn new(
        axiom_set: AxiomSet,
        cascade: CascadeGraph,
        behaviors: BehaviorSet,
    ) -> Self {
        Self {
            declared_axiom_set: axiom_set,
            declared_cascade: cascade,
            declared_behaviors: behaviors,
            sandbox_axiom_set: None,
            sandbox_cascade: None,
            sandbox_behaviors: None,
            current_delta: None,
        }
    }

    /// Is a simulation currently active?
    pub fn is_active(&self) -> bool {
        self.sandbox_axiom_set.is_some()
    }

    /// Deep copy the declared world into the sandbox.
    pub fn begin_simulation(&mut self) {
        self.sandbox_axiom_set = Some(self.declared_axiom_set.clone());
        self.sandbox_cascade = Some(self.declared_cascade.clone());
        self.sandbox_behaviors = Some(self.declared_behaviors.clone());
        self.current_delta = Some(SimulationDelta::empty());
    }

    /// Flip an axiom in the sandbox — temporarily supersede it with a new statement.
    /// Propagates the cascade through the sandbox CascadeGraph.
    /// Returns the nodes affected by this flip.
    pub fn flip(
        &mut self,
        axiom_id: &str,
        new_statement: String,
    ) -> Result<Vec<String>, SimulationError> {
        let sandbox = self.sandbox_axiom_set.as_mut()
            .ok_or(SimulationError::NotActive)?;
        let cascade = self.sandbox_cascade.as_ref()
            .ok_or(SimulationError::NotActive)?;
        let delta = self.current_delta.as_mut()
            .ok_or(SimulationError::NotActive)?;

        // Supersede the axiom in the sandbox
        let new_id = format!("SIM-{}", axiom_id);
        let found = sandbox.supersede(
            axiom_id,
            new_id.clone(),
            new_statement,
            chrono::Utc::now(),
            "simulator".to_string(),
        );

        if !found {
            return Err(SimulationError::AxiomNotFound(axiom_id.to_string()));
        }

        delta.axioms_flipped.push(axiom_id.to_string());

        // Propagate cascade — find all affected nodes
        let affected = cascade.full_cascade_for(axiom_id);
        let affected_strings: Vec<String> = affected.iter().map(|s| s.to_string()).collect();
        delta.nodes_affected.extend(affected_strings.clone());

        // Collect layers touched
        for node_id in &affected_strings {
            if let Some(node) = cascade.nodes.get(node_id.as_str()) {
                if let Some(ref layer) = node.layer {
                    if !delta.layers_touched.contains(layer) {
                        delta.layers_touched.push(layer.clone());
                    }
                }
            }
        }

        // Re-evaluate which behaviors are now blocked/enabled
        self.update_behavior_delta();

        Ok(affected_strings)
    }

    /// Execute a behavior in the sandbox.
    pub fn execute(
        &mut self,
        behavior_id: &str,
    ) -> Result<Vec<String>, SimulationError> {
        let sandbox = self.sandbox_axiom_set.as_mut()
            .ok_or(SimulationError::NotActive)?;
        let cascade = self.sandbox_cascade.as_ref()
            .ok_or(SimulationError::NotActive)?;
        let behaviors = self.sandbox_behaviors.as_ref()
            .ok_or(SimulationError::NotActive)?;
        let delta = self.current_delta.as_mut()
            .ok_or(SimulationError::NotActive)?;

        match behaviors.execute(behavior_id, sandbox, cascade) {
            Ok(added) => {
                delta.axioms_added.extend(added.clone());
                self.update_behavior_delta();
                Ok(added)
            }
            Err(blockages) => {
                let reasons: Vec<String> = blockages
                    .iter()
                    .map(|b| format!("{}: {}", b.behavior_id, b.axiom))
                    .collect();
                Err(SimulationError::BehaviorBlocked(reasons.join("; ")))
            }
        }
    }

    /// Execute a sequence of behaviors in the sandbox.
    pub fn sequence(
        &mut self,
        behavior_ids: &[&str],
    ) -> Result<Vec<String>, SimulationError> {
        let mut all_added = vec![];
        for &id in behavior_ids {
            let added = self.execute(id)?;
            all_added.extend(added);
        }
        Ok(all_added)
    }

    /// Get the current simulation delta.
    pub fn delta(&self) -> Result<&SimulationDelta, SimulationError> {
        self.current_delta.as_ref().ok_or(SimulationError::NotActive)
    }

    /// Commit — declare sandbox axioms into the declared world.
    /// Returns the delta of everything that changed.
    pub fn commit(&mut self) -> Result<SimulationDelta, SimulationError> {
        let sandbox = self.sandbox_axiom_set.take()
            .ok_or(SimulationError::NotActive)?;
        let cascade = self.sandbox_cascade.take()
            .ok_or(SimulationError::NotActive)?;
        let behaviors = self.sandbox_behaviors.take()
            .ok_or(SimulationError::NotActive)?;
        let delta = self.current_delta.take()
            .ok_or(SimulationError::NotActive)?;

        self.declared_axiom_set = sandbox;
        self.declared_cascade = cascade;
        self.declared_behaviors = behaviors;

        Ok(delta)
    }

    /// Discard — sandbox destroyed, declared world unchanged.
    pub fn discard(&mut self) -> Result<SimulationDelta, SimulationError> {
        let delta = self.current_delta.take()
            .ok_or(SimulationError::NotActive)?;

        self.sandbox_axiom_set = None;
        self.sandbox_cascade = None;
        self.sandbox_behaviors = None;

        Ok(delta)
    }

    /// Access the sandbox axiom set (for inspection during simulation).
    pub fn sandbox_axioms(&self) -> Result<&AxiomSet, SimulationError> {
        self.sandbox_axiom_set.as_ref().ok_or(SimulationError::NotActive)
    }

    /// Access the declared axiom set.
    pub fn declared_axioms(&self) -> &AxiomSet {
        &self.declared_axiom_set
    }

    // -----------------------------------------------------------------------
    // Private
    // -----------------------------------------------------------------------

    fn update_behavior_delta(&mut self) {
        let Some(ref sandbox) = self.sandbox_axiom_set else { return };
        let Some(ref cascade) = self.sandbox_cascade else { return };
        let Some(ref behaviors) = self.sandbox_behaviors else { return };
        let Some(ref mut delta) = self.current_delta else { return };

        // Compare sandbox behavior availability against declared world
        let declared_available: Vec<&str> = self.declared_behaviors
            .behaviors_available_in(&self.declared_axiom_set, &self.declared_cascade)
            .iter()
            .map(|b| b.id.as_str())
            .collect();

        let sandbox_available: Vec<String> = behaviors
            .behaviors_available_in(sandbox, cascade)
            .iter()
            .map(|b| b.id.clone())
            .collect();

        // Newly blocked
        delta.behaviors_blocked = declared_available
            .iter()
            .filter(|id| !sandbox_available.iter().any(|s| s == *id))
            .map(|s| s.to_string())
            .collect();

        // Newly enabled
        delta.behaviors_enabled = sandbox_available
            .iter()
            .filter(|id| !declared_available.contains(&id.as_str()))
            .cloned()
            .collect();
    }
}

#[derive(Debug)]
pub enum SimulationError {
    NotActive,
    AxiomNotFound(String),
    BehaviorBlocked(String),
}

impl std::fmt::Display for SimulationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SimulationError::NotActive => write!(f, "no simulation active — call begin_simulation first"),
            SimulationError::AxiomNotFound(id) => write!(f, "axiom not found in sandbox: {id}"),
            SimulationError::BehaviorBlocked(reason) => write!(f, "behavior blocked: {reason}"),
        }
    }
}
