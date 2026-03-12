use std::time::Duration;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum AxiomError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Chain integrity violation: {0}")]
    Integrity(String),

    #[error("Chain not initialized — call init() first")]
    NotInitialized,

    #[error("Chain already initialized")]
    AlreadyInitialized,

    #[error("Cursor '{0}' not found")]
    CursorNotFound(String),

    #[error("Cursor '{0}' already exists")]
    CursorExists(String),

    #[error("Already at genesis block")]
    AtGenesis,

    #[error("Already at head block")]
    AtHead,

    #[error("Block {0} not found")]
    BlockNotFound(u64),

    #[error("Insufficient signatures: got {got}, need {need}")]
    InsufficientSignatures { got: u32, need: u32 },

    #[error("Cooling off period not elapsed: {elapsed:?} of {required:?}")]
    CoolingOffNotElapsed { required: Duration, elapsed: Duration },

    #[error("Invalid block: {0}")]
    InvalidBlock(String),

    #[error("WAL recovery failed: {0}")]
    WalRecovery(String),

    #[error("Supersession target '{0}' not found on chain")]
    SupersessionTargetNotFound(String),
}

pub type Result<T> = std::result::Result<T, AxiomError>;
