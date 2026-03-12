use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use chrono::Utc;
use sha2::{Digest, Sha256};

use crate::block::*;
use crate::error::{AxiomError, Result};
use crate::wal::WriteAheadLog;

const GENESIS_PREVIOUS_HASH: &str =
    "0000000000000000000000000000000000000000000000000000000000000000";

/// The axiom chain — an immutable, append-only, file-backed blockchain.
///
/// All blocks are held in memory for O(1) random access by `block_id`.
/// The chain file (`chain.jsonl`) is the durable store; one JSON record per line.
/// A WAL ensures no entry is ever lost, even on crash.
pub struct Chain {
    chain_path: PathBuf,
    rejections_path: PathBuf,
    wal: WriteAheadLog,
    /// In-memory block store — index == block_id
    blocks: Vec<ChainRecord>,
    project_id: Option<String>,
    chain_id: Option<String>,
}

impl Chain {
    /// Open (or prepare to create) a chain rooted at `dir`.
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir)?;

        let chain_path = dir.join("chain.jsonl");
        let rejections_path = dir.join("rejections.jsonl");
        let wal_path = dir.join("chain.wal");

        let mut chain = Self {
            chain_path,
            rejections_path,
            wal: WriteAheadLog::new(wal_path),
            blocks: Vec::new(),
            project_id: None,
            chain_id: None,
        };

        // Crash recovery — replay WAL before loading
        chain.recover_wal()?;

        // Load full chain into memory
        chain.load()?;

        // Resolve supersession status in-memory
        chain.resolve_supersessions();

        Ok(chain)
    }

    // -----------------------------------------------------------------------
    // Initialisation
    // -----------------------------------------------------------------------

    /// Create the genesis block. Fails if the chain already has blocks.
    pub fn init(
        &mut self,
        project_id: &str,
        chain_id: &str,
        declared_by: &str,
        participant_name: &str,
        signature: &str,
    ) -> Result<&Block> {
        if !self.blocks.is_empty() {
            return Err(AxiomError::AlreadyInitialized);
        }

        let now = Utc::now();
        let genesis = Block::Genesis(GenesisBlock {
            base: BaseBlock {
                block_id: 0,
                axiom_id: format!("AX-{}-00000", project_id.to_uppercase()),
                project_id: project_id.to_string(),
                chain_id: chain_id.to_string(),
                statement: format!(
                    "the {} world is declared into existence",
                    project_id.to_lowercase()
                ),
                declared_at: now,
                declared_by: declared_by.to_string(),
                signature: signature.to_string(),
                required_signatures: 1,
                signatures: vec![SignatureRecord {
                    public_key: declared_by.to_string(),
                    signed_at: now,
                }],
                status: BlockStatus::Active,
                superseded_at: None,
                superseded_by: None,
            },
            participants: vec![Participant {
                public_key: declared_by.to_string(),
                name: participant_name.to_string(),
                role: "sovereign".to_string(),
                joined_at: now,
            }],
            parent_chain: None,
        });

        self.project_id = Some(project_id.to_string());
        self.chain_id = Some(chain_id.to_string());

        self.append_block(genesis)?;
        Ok(&self.blocks.last().unwrap().block)
    }

    // -----------------------------------------------------------------------
    // Append
    // -----------------------------------------------------------------------

    /// Append a block to the chain via the WAL.
    pub fn append_block(&mut self, block: Block) -> Result<()> {
        // Validate block_id is sequential
        let expected_id = self.blocks.len() as u64;
        if block.block_id() != expected_id {
            return Err(AxiomError::InvalidBlock(format!(
                "expected block_id {expected_id}, got {}",
                block.block_id()
            )));
        }

        let previous_hash = if self.blocks.is_empty() {
            GENESIS_PREVIOUS_HASH.to_string()
        } else {
            self.blocks.last().unwrap().block_hash.clone()
        };

        let block_hash = compute_hash(&previous_hash, &block)?;

        let record = ChainRecord {
            block_hash,
            previous_hash,
            block,
        };

        // WAL → chain file → clear WAL
        self.wal.stage(&record)?;
        self.append_record_to_file(&record)?;
        self.wal.clear()?;

        // If this is a supersession, resolve the target in-memory
        if let Block::Supersession(ref sup) = record.block {
            let supersedes = sup.supersedes.clone();
            let axiom_id = record.block.axiom_id().to_string();
            self.blocks.push(record);
            self.mark_superseded_in_memory(&supersedes, &axiom_id);
        } else {
            self.blocks.push(record);
        }

        Ok(())
    }

    /// Append a rejection record to the rejections file.
    pub fn append_rejection(&self, rejection: &RejectionRecord) -> Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.rejections_path)?;

        let json = serde_json::to_string(rejection)?;
        writeln!(file, "{json}")?;
        file.sync_all()?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Reads
    // -----------------------------------------------------------------------

    /// Get a block by its `block_id`. O(1).
    pub fn get_block(&self, block_id: u64) -> Result<&Block> {
        self.blocks
            .get(block_id as usize)
            .map(|r| &r.block)
            .ok_or(AxiomError::BlockNotFound(block_id))
    }

    /// Get the full chain record (block + hashes) by `block_id`.
    pub fn get_record(&self, block_id: u64) -> Result<&ChainRecord> {
        self.blocks
            .get(block_id as usize)
            .ok_or(AxiomError::BlockNotFound(block_id))
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// `block_id` of the head block, or `None` if the chain is empty.
    pub fn head_id(&self) -> Option<u64> {
        if self.blocks.is_empty() {
            None
        } else {
            Some((self.blocks.len() - 1) as u64)
        }
    }

    pub fn genesis(&self) -> Result<&Block> {
        self.get_block(0)
    }

    pub fn head(&self) -> Result<&Block> {
        let id = self.head_id().ok_or(AxiomError::NotInitialized)?;
        self.get_block(id)
    }

    /// Iterate all blocks from genesis to head.
    pub fn iter(&self) -> impl Iterator<Item = &Block> {
        self.blocks.iter().map(|r| &r.block)
    }

    /// Iterate all chain records from genesis to head.
    pub fn records(&self) -> impl Iterator<Item = &ChainRecord> {
        self.blocks.iter()
    }

    /// The next `block_id` that will be assigned.
    pub fn next_block_id(&self) -> u64 {
        self.blocks.len() as u64
    }

    /// Format the next axiom_id for this project.
    pub fn next_axiom_id(&self) -> String {
        let project = self
            .project_id
            .as_deref()
            .unwrap_or("UNKNOWN")
            .to_uppercase();
        let seq = self.blocks.len() as u64;
        format!("AX-{project}-{seq:05}")
    }

    /// Load all rejection records from disk.
    pub fn load_rejections(&self) -> Result<Vec<RejectionRecord>> {
        if !self.rejections_path.exists() {
            return Ok(Vec::new());
        }
        let file = File::open(&self.rejections_path)?;
        let reader = BufReader::new(file);
        let mut out = Vec::new();
        for line in reader.lines() {
            let line = line?;
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                out.push(serde_json::from_str(trimmed)?);
            }
        }
        Ok(out)
    }

    // -----------------------------------------------------------------------
    // Verification
    // -----------------------------------------------------------------------

    /// Verify the full chain: sequential block_ids, hash linkage, hash integrity.
    pub fn verify(&self) -> Result<()> {
        for (i, record) in self.blocks.iter().enumerate() {
            // Sequential block_id
            if record.block.block_id() != i as u64 {
                return Err(AxiomError::Integrity(format!(
                    "block_id mismatch at position {i}: expected {i}, got {}",
                    record.block.block_id()
                )));
            }

            // Previous-hash linkage
            let expected_prev = if i == 0 {
                GENESIS_PREVIOUS_HASH.to_string()
            } else {
                self.blocks[i - 1].block_hash.clone()
            };
            if record.previous_hash != expected_prev {
                return Err(AxiomError::Integrity(format!(
                    "previous_hash mismatch at block {i}"
                )));
            }

            // Block hash integrity — hash is computed from the canonical (active) block
            let canonical = canonical_block(&record.block);
            let computed = compute_hash(&record.previous_hash, &canonical)?;
            if record.block_hash != computed {
                return Err(AxiomError::Integrity(format!(
                    "block_hash mismatch at block {i}: stored={}, computed={computed}",
                    record.block_hash
                )));
            }
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Private
    // -----------------------------------------------------------------------

    fn load(&mut self) -> Result<()> {
        if !self.chain_path.exists() {
            return Ok(());
        }

        let file = File::open(&self.chain_path)?;
        let reader = BufReader::new(file);

        for line in reader.lines() {
            let line = line?;
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                let record: ChainRecord = serde_json::from_str(trimmed)?;
                self.blocks.push(record);
            }
        }

        if let Some(first) = self.blocks.first() {
            self.project_id = Some(first.block.project_id().to_string());
            self.chain_id = Some(first.block.base().chain_id.clone());
        }

        Ok(())
    }

    /// After loading, scan for supersession blocks and update in-memory status.
    fn resolve_supersessions(&mut self) {
        // Collect supersession mappings first to avoid borrow issues
        let mappings: Vec<(String, String)> = self
            .blocks
            .iter()
            .filter_map(|r| {
                if let Block::Supersession(ref sup) = r.block {
                    Some((sup.supersedes.clone(), r.block.axiom_id().to_string()))
                } else {
                    None
                }
            })
            .collect();

        for (target_axiom_id, superseded_by) in mappings {
            self.mark_superseded_in_memory(&target_axiom_id, &superseded_by);
        }
    }

    fn mark_superseded_in_memory(&mut self, axiom_id: &str, superseded_by: &str) {
        if let Some(record) = self.blocks.iter_mut().find(|r| r.block.axiom_id() == axiom_id) {
            let base = record.block.base_mut();
            base.status = BlockStatus::Superseded;
            base.superseded_at = Some(Utc::now());
            base.superseded_by = Some(superseded_by.to_string());
        }
    }

    fn recover_wal(&mut self) -> Result<()> {
        if let Some(record) = self.wal.recover()? {
            // Load chain to check if the record was already written
            self.load()?;

            let already_written = self.blocks.iter().any(|r| r.block_hash == record.block_hash);
            if !already_written {
                self.append_record_to_file(&record)?;
            }

            self.wal.clear()?;
            // Clear so load() rebuilds cleanly
            self.blocks.clear();
            self.project_id = None;
            self.chain_id = None;
        }
        Ok(())
    }

    fn append_record_to_file(&self, record: &ChainRecord) -> Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.chain_path)?;

        let json = serde_json::to_string(record)?;
        writeln!(file, "{json}")?;
        file.sync_all()?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Hashing
// ---------------------------------------------------------------------------

/// Produce a canonical copy of the block with mutable fields reset,
/// so hashes are stable regardless of supersession state.
fn canonical_block(block: &Block) -> Block {
    let mut canonical = block.clone();
    let base = canonical.base_mut();
    base.status = BlockStatus::Active;
    base.superseded_at = None;
    base.superseded_by = None;
    canonical
}

fn compute_hash(previous_hash: &str, block: &Block) -> Result<String> {
    let block_json = serde_json::to_string(block)?;
    let mut hasher = Sha256::new();
    hasher.update(previous_hash.as_bytes());
    hasher.update(block_json.as_bytes());
    Ok(format!("0x{}", hex::encode(hasher.finalize())))
}
