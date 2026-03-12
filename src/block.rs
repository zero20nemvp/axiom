use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Shared types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureRecord {
    pub public_key: String,
    pub signed_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockStatus {
    Active,
    Superseded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Participant {
    pub public_key: String,
    pub name: String,
    pub role: String,
    pub joined_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryMethod {
    ProductionIncident,
    Meeting,
    Review,
    AgentHalt,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExplicitRejection {
    pub rejected_by: String,
    pub rejected_at: DateTime<Utc>,
    pub reason: String,
}

// ---------------------------------------------------------------------------
// Base block — fields shared by every block type
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaseBlock {
    pub block_id: u64,
    pub axiom_id: String,
    pub project_id: String,
    pub chain_id: String,
    pub statement: String,
    pub declared_at: DateTime<Utc>,
    pub declared_by: String,
    pub signature: String,
    pub required_signatures: u32,
    pub signatures: Vec<SignatureRecord>,
    pub status: BlockStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_at: Option<DateTime<Utc>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
}

// ---------------------------------------------------------------------------
// Block variants
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenesisBlock {
    #[serde(flatten)]
    pub base: BaseBlock,
    pub participants: Vec<Participant>,
    pub parent_chain: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TruthBlock {
    #[serde(flatten)]
    pub base: BaseBlock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionBlock {
    #[serde(flatten)]
    pub base: BaseBlock,
    pub options_closed: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehaviorBlock {
    #[serde(flatten)]
    pub base: BaseBlock,
    pub story: String,
    pub actor: String,
    pub preconditions: Vec<String>,
    pub postconditions: Vec<String>,
    pub constraints: Vec<String>,
    /// Which world layer this behavior belongs to (e.g. "panda", "geounderwriting")
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnknownBlock {
    #[serde(flatten)]
    pub base: BaseBlock,
    pub discovered_via: DiscoveryMethod,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupersessionBlock {
    #[serde(flatten)]
    pub base: BaseBlock,
    pub supersedes: String,
    pub supersession_reason: String,
    pub context_shift: Vec<String>,
    pub options_closed: Vec<String>,
}

// ---------------------------------------------------------------------------
// Block enum — internally tagged by "type"
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Genesis(GenesisBlock),
    Truth(TruthBlock),
    Decision(DecisionBlock),
    Behavior(BehaviorBlock),
    Unknown(UnknownBlock),
    Supersession(SupersessionBlock),
}

impl Block {
    pub fn base(&self) -> &BaseBlock {
        match self {
            Block::Genesis(b) => &b.base,
            Block::Truth(b) => &b.base,
            Block::Decision(b) => &b.base,
            Block::Behavior(b) => &b.base,
            Block::Unknown(b) => &b.base,
            Block::Supersession(b) => &b.base,
        }
    }

    pub(crate) fn base_mut(&mut self) -> &mut BaseBlock {
        match self {
            Block::Genesis(b) => &mut b.base,
            Block::Truth(b) => &mut b.base,
            Block::Decision(b) => &mut b.base,
            Block::Behavior(b) => &mut b.base,
            Block::Unknown(b) => &mut b.base,
            Block::Supersession(b) => &mut b.base,
        }
    }

    pub fn block_id(&self) -> u64 {
        self.base().block_id
    }
    pub fn axiom_id(&self) -> &str {
        &self.base().axiom_id
    }
    pub fn project_id(&self) -> &str {
        &self.base().project_id
    }
    pub fn declared_at(&self) -> &DateTime<Utc> {
        &self.base().declared_at
    }
    pub fn declared_by(&self) -> &str {
        &self.base().declared_by
    }
    pub fn status(&self) -> &BlockStatus {
        &self.base().status
    }
    pub fn is_active(&self) -> bool {
        self.base().status == BlockStatus::Active
    }

    pub fn type_name(&self) -> &'static str {
        match self {
            Block::Genesis(_) => "genesis",
            Block::Truth(_) => "truth",
            Block::Decision(_) => "decision",
            Block::Behavior(_) => "behavior",
            Block::Unknown(_) => "unknown",
            Block::Supersession(_) => "supersession",
        }
    }
}

// ---------------------------------------------------------------------------
// On-disk chain record — block + integrity hashes
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainRecord {
    pub block_hash: String,
    pub previous_hash: String,
    pub block: Block,
}

// ---------------------------------------------------------------------------
// Rejection record — stored separately from blocks
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RejectionRecord {
    pub rejection_id: String,
    pub project_id: String,
    pub proposed_statement: String,
    pub proposed_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed_options_closed: Option<Vec<String>>,
    pub proposed_by: String,
    pub proposed_at: DateTime<Utc>,
    pub required_signatures: u32,
    pub signatures_received: u32,
    pub signatures: Vec<SignatureRecord>,
    pub explicit_rejections: Vec<ExplicitRejection>,
    pub timeout_at: DateTime<Utc>,
    pub outcome: String,
}
