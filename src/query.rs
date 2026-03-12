use chrono::{DateTime, Utc};

use crate::block::*;
use crate::chain::Chain;
use crate::error::Result;

/// Query engine — the minimum viable query set for hydrating the in-memory model.
///
/// All queries read from the in-memory chain. No disk I/O except `rejection_log`.
pub struct QueryEngine<'a> {
    chain: &'a Chain,
}

impl<'a> QueryEngine<'a> {
    pub fn new(chain: &'a Chain) -> Self {
        Self { chain }
    }

    /// All blocks on the chain.
    pub fn all_blocks(&self) -> Vec<&Block> {
        self.chain.iter().collect()
    }

    /// Blocks filtered by type name (genesis, truth, decision, behavior, unknown, supersession).
    pub fn blocks_by_type(&self, type_name: &str) -> Vec<&Block> {
        self.chain
            .iter()
            .filter(|b| b.type_name() == type_name)
            .collect()
    }

    /// Blocks that were active at a given moment in time.
    pub fn blocks_at_moment(&self, timestamp: &DateTime<Utc>) -> Vec<&Block> {
        self.chain
            .iter()
            .filter(|b| {
                // Must have been declared at or before the moment
                b.declared_at() <= timestamp
            })
            .filter(|b| {
                // Must not have been superseded before the moment
                match b.base().superseded_at {
                    Some(ref sup_at) => sup_at > timestamp,
                    None => true,
                }
            })
            .collect()
    }

    /// Currently active blocks (not superseded).
    pub fn active_blocks(&self) -> Vec<&Block> {
        self.chain.iter().filter(|b| b.is_active()).collect()
    }

    /// Superseded blocks.
    pub fn superseded_blocks(&self) -> Vec<&Block> {
        self.chain.iter().filter(|b| !b.is_active()).collect()
    }

    /// Open unknowns — unknown-type blocks that are still active.
    pub fn open_unknowns(&self) -> Vec<&Block> {
        self.chain
            .iter()
            .filter(|b| matches!(b, Block::Unknown(_)) && b.is_active())
            .collect()
    }

    /// Full rejection log from disk.
    pub fn rejection_log(&self) -> Result<Vec<RejectionRecord>> {
        self.chain.load_rejections()
    }

    /// Blocks declared by a specific public key.
    pub fn blocks_by_declarer(&self, public_key: &str) -> Vec<&Block> {
        self.chain
            .iter()
            .filter(|b| b.declared_by() == public_key)
            .collect()
    }

    /// Follow the supersession chain starting from `axiom_id`.
    /// Returns the original block and every block that superseded it, in order.
    pub fn supersession_chain(&self, axiom_id: &str) -> Vec<&Block> {
        let mut trail = Vec::new();
        let mut current_id = axiom_id.to_string();

        loop {
            let block = self.chain.iter().find(|b| b.axiom_id() == current_id);
            match block {
                Some(b) => {
                    trail.push(b);
                    match &b.base().superseded_by {
                        Some(next) => current_id = next.clone(),
                        None => break,
                    }
                }
                None => break,
            }
        }

        trail
    }

    /// Blocks that reference parent/cross chains (genesis blocks with parent_chain set).
    pub fn cross_chain_references(&self) -> Vec<&Block> {
        self.chain
            .iter()
            .filter(|b| {
                if let Block::Genesis(g) = b {
                    g.parent_chain.is_some()
                } else {
                    false
                }
            })
            .collect()
    }
}
