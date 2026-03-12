use crate::block::*;
use crate::chain::Chain;
use chrono::Utc;

/// A proposed axiom extracted by the scanner or SLM interpreter.
/// Carries everything needed for the review session to present to the human
/// and convert to a chain block on approval.
#[derive(Debug, Clone)]
pub struct Candidate {
    pub candidate_type: CandidateType,
    pub raw_text: String,
    pub statement: String,
    pub source: String,
    pub evidence: String,
    /// One sentence explaining why this is an axiom candidate (from SLM).
    /// Shown in review session for fast human judgment.
    pub reasoning: Option<String>,
    pub actor: Option<String>,
    pub preconditions: Vec<String>,
    pub postconditions: Vec<String>,
    pub confidence: Confidence,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CandidateType {
    Truth,
    Decision,
    Behavior,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

impl Confidence {
    pub fn downgrade(self) -> Self {
        match self {
            Confidence::High => Confidence::Medium,
            Confidence::Medium => Confidence::Low,
            Confidence::Low => Confidence::Low,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Confidence::High => "HIGH",
            Confidence::Medium => "MEDIUM",
            Confidence::Low => "LOW",
        }
    }
}

impl std::fmt::Display for CandidateType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CandidateType::Truth => write!(f, "truth"),
            CandidateType::Decision => write!(f, "decision"),
            CandidateType::Behavior => write!(f, "behavior"),
            CandidateType::Unknown => write!(f, "unknown"),
        }
    }
}

impl Candidate {
    /// Append this candidate as a block on the chain.
    /// The human has approved it — this is a genuine declaration.
    pub fn commit_to_chain(
        &self,
        chain: &mut Chain,
        declared_by: &str,
        signature: &str,
        statement_override: Option<String>,
    ) -> crate::Result<()> {
        let statement = statement_override.unwrap_or_else(|| self.statement.clone());
        let now = Utc::now();

        let base = BaseBlock {
            block_id: chain.next_block_id(),
            axiom_id: chain.next_axiom_id(),
            project_id: chain
                .genesis()
                .map(|g| g.project_id().to_string())
                .unwrap_or_default(),
            chain_id: chain
                .genesis()
                .map(|g| g.base().chain_id.clone())
                .unwrap_or_default(),
            statement,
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
        };

        let block = match self.candidate_type {
            CandidateType::Truth | CandidateType::Unknown => {
                Block::Truth(TruthBlock { base })
            }
            CandidateType::Decision => Block::Decision(DecisionBlock {
                base,
                options_closed: vec![],
            }),
            CandidateType::Behavior => Block::Behavior(BehaviorBlock {
                base,
                story: self.statement.clone(),
                actor: self.actor.clone().unwrap_or_else(|| "system".to_string()),
                preconditions: self.preconditions.clone(),
                postconditions: self.postconditions.clone(),
                constraints: vec![],
                layer: None,
            }),
        };

        chain.append_block(block)
    }
}
