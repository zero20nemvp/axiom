use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

use crate::block::ChainRecord;
use crate::error::{AxiomError, Result};

/// Single-entry write-ahead log for chain durability.
///
/// Protocol:
///   1. Stage record to WAL (fsync)
///   2. Append record to chain file (fsync)
///   3. Clear WAL
///
/// On crash recovery: if WAL has a record, replay it to the chain file.
pub struct WriteAheadLog {
    path: PathBuf,
}

impl WriteAheadLog {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Stage a record. Blocks until fsynced.
    pub fn stage(&self, record: &ChainRecord) -> Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&self.path)?;

        let json = serde_json::to_string(record)?;
        writeln!(file, "{json}")?;
        file.sync_all()?;
        Ok(())
    }

    /// Clear the WAL after a successful chain commit.
    pub fn clear(&self) -> Result<()> {
        if self.path.exists() {
            fs::remove_file(&self.path)?;
        }
        Ok(())
    }

    /// Recover a pending record from the WAL (startup only).
    pub fn recover(&self) -> Result<Option<ChainRecord>> {
        if !self.path.exists() {
            return Ok(None);
        }

        let file = File::open(&self.path)?;
        let reader = BufReader::new(file);

        for line in reader.lines() {
            let line = line?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let record: ChainRecord = serde_json::from_str(trimmed)
                .map_err(|e| AxiomError::WalRecovery(format!("corrupt WAL: {e}")))?;
            return Ok(Some(record));
        }

        // WAL file exists but is empty — clean it up
        self.clear()?;
        Ok(None)
    }
}
