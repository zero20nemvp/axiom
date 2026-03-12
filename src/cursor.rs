use std::collections::HashMap;
use std::path::Path;

use crate::block::Block;
use crate::chain::Chain;
use crate::error::{AxiomError, Result};

/// A named, independent position on the chain.
struct Cursor {
    position: u64,
}

/// Manages all cursors. Cursors are in-memory only — creating and destroying
/// them has no effect on the chain.
pub struct CursorSet {
    cursors: HashMap<String, Cursor>,
}

impl CursorSet {
    pub fn new() -> Self {
        Self {
            cursors: HashMap::new(),
        }
    }

    /// Load cursor positions from a JSON file. Returns empty set if file missing.
    pub fn load_from(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::new());
        }
        let data = std::fs::read_to_string(path)?;
        let positions: HashMap<String, u64> = serde_json::from_str(&data)?;
        let mut set = Self::new();
        for (name, pos) in positions {
            set.cursors.insert(name, Cursor { position: pos });
        }
        Ok(set)
    }

    /// Persist cursor positions to a JSON file.
    pub fn save_to(&self, path: &Path) -> Result<()> {
        let positions: HashMap<&str, u64> = self
            .cursors
            .iter()
            .map(|(name, cursor)| (name.as_str(), cursor.position))
            .collect();
        let json = serde_json::to_string_pretty(&positions)?;
        std::fs::write(path, json)?;
        Ok(())
    }

    /// Create a cursor positioned at the head block.
    pub fn create(&mut self, name: &str, chain: &Chain) -> Result<()> {
        if self.cursors.contains_key(name) {
            return Err(AxiomError::CursorExists(name.to_string()));
        }
        let head = chain.head_id().ok_or(AxiomError::NotInitialized)?;
        self.cursors
            .insert(name.to_string(), Cursor { position: head });
        Ok(())
    }

    /// Create a cursor positioned at the genesis block.
    pub fn create_at_genesis(&mut self, name: &str, chain: &Chain) -> Result<()> {
        if chain.is_empty() {
            return Err(AxiomError::NotInitialized);
        }
        if self.cursors.contains_key(name) {
            return Err(AxiomError::CursorExists(name.to_string()));
        }
        self.cursors.insert(
            name.to_string(),
            Cursor { position: 0 },
        );
        Ok(())
    }

    /// Create a cursor at an arbitrary block_id.
    pub fn create_at(&mut self, name: &str, block_id: u64, chain: &Chain) -> Result<()> {
        // Validate that the block exists
        chain.get_block(block_id)?;
        if self.cursors.contains_key(name) {
            return Err(AxiomError::CursorExists(name.to_string()));
        }
        self.cursors
            .insert(name.to_string(), Cursor { position: block_id });
        Ok(())
    }

    /// Destroy a cursor.
    pub fn destroy(&mut self, name: &str) -> Result<()> {
        self.cursors
            .remove(name)
            .ok_or(AxiomError::CursorNotFound(name.to_string()))?;
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Navigation
    // -----------------------------------------------------------------------

    /// The block the cursor is currently pointing at.
    pub fn current<'a>(&self, name: &str, chain: &'a Chain) -> Result<&'a Block> {
        let cursor = self.get(name)?;
        chain.get_block(cursor.position)
    }

    /// Peek at the next block without moving.
    pub fn next<'a>(&self, name: &str, chain: &'a Chain) -> Result<&'a Block> {
        let cursor = self.get(name)?;
        let head = chain.head_id().ok_or(AxiomError::NotInitialized)?;
        if cursor.position >= head {
            return Err(AxiomError::AtHead);
        }
        chain.get_block(cursor.position + 1)
    }

    /// Peek at the previous block without moving.
    pub fn previous<'a>(&self, name: &str, chain: &'a Chain) -> Result<&'a Block> {
        let cursor = self.get(name)?;
        if cursor.position == 0 {
            return Err(AxiomError::AtGenesis);
        }
        chain.get_block(cursor.position - 1)
    }

    /// Move the cursor forward by one block. Returns the new current block.
    pub fn move_forward<'a>(&mut self, name: &str, chain: &'a Chain) -> Result<&'a Block> {
        let cursor = self.get_mut(name)?;
        let head = chain.head_id().ok_or(AxiomError::NotInitialized)?;
        if cursor.position >= head {
            return Err(AxiomError::AtHead);
        }
        cursor.position += 1;
        chain.get_block(cursor.position)
    }

    /// Move the cursor backward by one block. Returns the new current block.
    pub fn move_backward<'a>(&mut self, name: &str, chain: &'a Chain) -> Result<&'a Block> {
        let cursor = self.get_mut(name)?;
        if cursor.position == 0 {
            return Err(AxiomError::AtGenesis);
        }
        cursor.position -= 1;
        chain.get_block(cursor.position)
    }

    // -----------------------------------------------------------------------
    // Boundary awareness
    // -----------------------------------------------------------------------

    pub fn is_at_genesis(&self, name: &str) -> Result<bool> {
        Ok(self.get(name)?.position == 0)
    }

    pub fn is_at_head(&self, name: &str, chain: &Chain) -> Result<bool> {
        let cursor = self.get(name)?;
        let head = chain.head_id().ok_or(AxiomError::NotInitialized)?;
        Ok(cursor.position == head)
    }

    pub fn can_move_forward(&self, name: &str, chain: &Chain) -> Result<bool> {
        let cursor = self.get(name)?;
        let head = chain.head_id().ok_or(AxiomError::NotInitialized)?;
        Ok(cursor.position < head)
    }

    pub fn can_move_backward(&self, name: &str) -> Result<bool> {
        Ok(self.get(name)?.position > 0)
    }

    // -----------------------------------------------------------------------
    // Reset
    // -----------------------------------------------------------------------

    pub fn reset_to_genesis(&mut self, name: &str) -> Result<()> {
        self.get_mut(name)?.position = 0;
        Ok(())
    }

    pub fn reset_to_head(&mut self, name: &str, chain: &Chain) -> Result<()> {
        let head = chain.head_id().ok_or(AxiomError::NotInitialized)?;
        self.get_mut(name)?.position = head;
        Ok(())
    }

    pub fn reset_all_to_genesis(&mut self) {
        for cursor in self.cursors.values_mut() {
            cursor.position = 0;
        }
    }

    pub fn reset_all_to_head(&mut self, chain: &Chain) -> Result<()> {
        let head = chain.head_id().ok_or(AxiomError::NotInitialized)?;
        for cursor in self.cursors.values_mut() {
            cursor.position = head;
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Introspection
    // -----------------------------------------------------------------------

    pub fn position(&self, name: &str) -> Result<u64> {
        Ok(self.get(name)?.position)
    }

    pub fn names(&self) -> Vec<&str> {
        self.cursors.keys().map(|s| s.as_str()).collect()
    }

    pub fn count(&self) -> usize {
        self.cursors.len()
    }

    // -----------------------------------------------------------------------
    // Private
    // -----------------------------------------------------------------------

    fn get(&self, name: &str) -> Result<&Cursor> {
        self.cursors
            .get(name)
            .ok_or(AxiomError::CursorNotFound(name.to_string()))
    }

    fn get_mut(&mut self, name: &str) -> Result<&mut Cursor> {
        self.cursors
            .get_mut(name)
            .ok_or(AxiomError::CursorNotFound(name.to_string()))
    }
}

impl Default for CursorSet {
    fn default() -> Self {
        Self::new()
    }
}
