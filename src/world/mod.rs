use std::path::Path;

use chrono::Utc;

use crate::chain::Chain;
use crate::world::axiom_set::AxiomSet;
use crate::world::cascade::CascadeGraph;
use crate::world::derive::DomainDeriver;
use crate::world::domain::DomainModel;

pub mod axiom_set;
pub mod cascade;
pub mod derive;
pub mod domain;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct World {
    pub project_id: String,
    pub chain_id: String,
    pub built_at: String,
    pub built_from_block: u64,
    pub axiom_set: AxiomSet,
    pub cascade_graph: CascadeGraph,
    pub domain_model: DomainModel,
}

impl World {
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

        // 2. Build axiom set and cascade graph from blocks
        println!("  applying {} blocks...", chain.len());
        let mut axiom_set = AxiomSet::new();

        for block in chain.iter().skip(1) {
            axiom_set.apply_block(block);
        }

        let cascade = CascadeGraph::from_blocks(chain.iter().skip(1));

        let axiom_hash = axiom_set.hash();
        let last_block_id = chain.head().map(|b| b.block_id()).unwrap_or(0);

        // 3. Load existing world.json if present — check if domain model
        //    is still valid for this axiom set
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

        // 4. Derive domain model if needed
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

        // 5. Assemble world
        let world = World {
            project_id,
            chain_id,
            built_at: Utc::now().to_rfc3339(),
            built_from_block: last_block_id,
            axiom_set,
            cascade_graph: cascade,
            domain_model,
        };

        // 6. Write world.json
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
