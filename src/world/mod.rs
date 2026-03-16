use std::path::Path;

use chrono::Utc;

use crate::chain::Chain;
use crate::world::axiom_set::AxiomSet;
use crate::world::behavior_set::BehaviorSet;
use crate::world::cascade::CascadeGraph;
use crate::world::claude::AxiomCandidate;
use crate::world::derive::DomainDeriver;
use crate::world::domain::DomainModel;
use crate::world::glossary::Glossary;
use crate::world::scanner::Anomaly;
use crate::world::simulator::Simulator;

pub mod axiom_set;
pub mod behavior_set;
pub mod cascade;
pub mod claude;
pub mod derive;
pub mod domain;
pub mod glossary;
pub mod scanner;
pub mod simulator;

/// The complete in-memory world model.
///
/// Build order:
///   AxiomSet (declared by human)
///     → CascadeGraph (built from AxiomSet)
///     → DomainModel (generated from AxiomSet + CascadeGraph)
///     → BehaviorSet (declared against DomainModel)
///     → Simulator (built from all four)
///     → StructuralScanner (anomaly detection from AxiomSet + CascadeGraph)
///     → ClaudeInterpreter (anomalies → axiom candidates, if API key present)
///     → World is live, queryable, simulatable
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct World {
    pub project_id: String,
    pub chain_id: String,
    pub built_at: String,
    pub built_from_block: u64,
    pub axiom_set: AxiomSet,
    pub cascade_graph: CascadeGraph,
    pub domain_model: DomainModel,
    pub behavior_set: BehaviorSet,
    pub glossary: Glossary,
    pub simulator: Simulator,
    /// Structural anomalies detected by the scanner.
    #[serde(default)]
    pub anomalies: Vec<Anomaly>,
    /// Axiom candidates proposed by the Claude interpretation layer.
    #[serde(default)]
    pub candidates: Vec<AxiomCandidate>,
}

impl World {
    /// Build the complete world from the chain on disk.
    ///
    /// 1. Read chain
    /// 2. Build AxiomSet from active blocks
    /// 3. Build CascadeGraph from AxiomSet
    /// 4. Derive DomainModel (or reuse if axiom set unchanged)
    /// 5. Build BehaviorSet from behavior axioms
    /// 6. Build Glossary
    /// 7. Build Simulator
    /// 8. Run structural scanner
    /// 9. Run Claude interpreter (if ANTHROPIC_API_KEY set)
    /// 10. Write world.json
    pub fn build(dir: &Path) -> Result<Self, BuildError> {
        // 1. Open chain
        println!("  reading chain...");
        let chain = Chain::open(dir).map_err(|e| {
            BuildError::ChainRead(format!("{e}"))
        })?;

        if chain.is_empty() {
            return Err(BuildError::EmptyChain);
        }

        let genesis = chain.genesis().map_err(|e| {
            BuildError::ChainRead(format!("{e}"))
        })?;
        let project_id = genesis.project_id().to_string();
        let chain_id = genesis.base().chain_id.clone();

        // 2. Build axiom set from blocks
        println!("  applying {} blocks...", chain.len());
        let mut axiom_set = AxiomSet::new();
        for block in chain.iter().skip(1) {
            axiom_set.apply_block(block);
        }

        // 3. Build cascade graph from axiom set
        let cascade = CascadeGraph::build(&axiom_set);

        let cycles = cascade.detect_cycles();
        if !cycles.is_empty() {
            eprintln!("  warning: cascade cycle detected: {}", cycles.join(" → "));
        }

        let axiom_hash = axiom_set.hash();
        let last_block_id = chain.head().map(|b| b.block_id()).unwrap_or(0);

        // 4. Load existing world.json if present — check if domain model is still valid
        let world_path = dir.join("world.json");

        let existing_domain = if world_path.exists() {
            let content = std::fs::read_to_string(&world_path).ok();
            content.and_then(|c| {
                let existing: World = serde_json::from_str(&c).ok()?;
                if existing.domain_model.derived_from_hash.as_deref()
                    == Some(&axiom_hash)
                {
                    println!("  axiom set unchanged — reusing domain model");
                    Some(existing.domain_model)
                } else {
                    None
                }
            })
        } else {
            None
        };

        let domain_model = if let Some(existing) = existing_domain {
            existing
        } else {
            println!("  loading model...");
            let deriver = DomainDeriver::load().map_err(|e| {
                BuildError::ModelLoad(format!("{e}"))
            })?;

            println!("  deriving domain model from {} active axioms...", axiom_set.active.len());
            let mut model = deriver.derive(&axiom_set);
            model.derived_from_hash = Some(axiom_hash);
            model.derived_at = Some(Utc::now().to_rfc3339());
            model
        };

        // 5. Build behavior set from behavior axioms
        let behavior_set = BehaviorSet::from_axiom_set(&axiom_set);

        // 6. Build glossary from axiom statements
        let glossary = Glossary::build(&axiom_set);

        // 7. Build simulator from all four
        let simulator = Simulator::new(
            axiom_set.clone(),
            cascade.clone(),
            behavior_set.clone(),
        );

        // 8. Structural scan — cheap, local, exhaustive
        println!("  scanning for structural anomalies...");
        let anomalies = scanner::scan(&axiom_set, &cascade);
        println!("  {} anomalies found", anomalies.len());

        // 9. Claude interpretation — expensive, targeted, shells out to claude CLI
        let candidates = if anomalies.is_empty() {
            println!("  no anomalies — skipping Claude interpretation");
            vec![]
        } else {
            println!("  interpreting {} anomalies via Claude...", anomalies.len());
            match claude::interpret(&anomalies, &axiom_set) {
                Ok(candidates) => {
                    println!("  {} axiom candidates proposed", candidates.len());
                    candidates
                }
                Err(claude::InterpreterError::NoCli(msg)) => {
                    println!("  {msg}");
                    println!("  (anomalies saved to world.json — interpret manually or install Claude Code)");
                    vec![]
                }
                Err(e) => {
                    eprintln!("  warning: Claude interpretation failed: {e}");
                    vec![]
                }
            }
        };

        // 10. Assemble world
        let world = World {
            project_id,
            chain_id,
            built_at: Utc::now().to_rfc3339(),
            built_from_block: last_block_id,
            axiom_set,
            cascade_graph: cascade,
            domain_model,
            behavior_set,
            glossary,
            simulator,
            anomalies,
            candidates,
        };

        // 11. Write world.json
        println!("  writing world.json...");
        world.write(&world_path)?;

        Ok(world)
    }

    pub fn write(&self, path: &Path) -> Result<(), BuildError> {
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(path, json)?;
        Ok(())
    }
}

#[derive(Debug)]
pub enum BuildError {
    EmptyChain,
    ChainRead(String),
    ModelLoad(String),
    Io(std::io::Error),
    Json(serde_json::Error),
}

impl std::fmt::Display for BuildError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuildError::EmptyChain => write!(f, "chain is empty"),
            BuildError::ChainRead(s) => write!(f, "chain read: {s}"),
            BuildError::ModelLoad(s) => write!(f, "model load: {s}"),
            BuildError::Io(e) => write!(f, "io: {e}"),
            BuildError::Json(e) => write!(f, "json: {e}"),
        }
    }
}

impl From<std::io::Error> for BuildError {
    fn from(e: std::io::Error) -> Self {
        BuildError::Io(e)
    }
}

impl From<serde_json::Error> for BuildError {
    fn from(e: serde_json::Error) -> Self {
        BuildError::Json(e)
    }
}
