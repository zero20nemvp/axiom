use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainModel {
    pub status: DomainModelStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derived_from_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derived_at: Option<String>,
    pub entities: Vec<Entity>,
    pub value_objects: Vec<ValueObject>,
    pub aggregates: Vec<Aggregate>,
    pub relationships: Vec<Relationship>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DomainModelStatus {
    Derived,
    Pending,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub name: String,
    pub fields: Vec<String>,
    pub constraints: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ValueObject {
    pub name: String,
    pub property_of: String,
    pub constraints: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Aggregate {
    pub root: String,
    pub contains: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relationship {
    pub from: String,
    pub to: String,
    #[serde(rename = "type")]
    pub rel_type: String,
}

// Intermediate struct matching raw SLM JSON output
#[derive(Debug, Deserialize)]
struct RawDomainModel {
    entities: Vec<Entity>,
    value_objects: Vec<ValueObject>,
    aggregates: Vec<Aggregate>,
    relationships: Vec<Relationship>,
}

impl DomainModel {
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        // Strip any markdown fences if SLM added them
        let clean = json
            .trim()
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim();

        let raw: RawDomainModel = serde_json::from_str(clean)?;

        Ok(Self {
            status: DomainModelStatus::Derived,
            derived_from_hash: None,
            derived_at: None,
            entities: raw.entities,
            value_objects: raw.value_objects,
            aggregates: raw.aggregates,
            relationships: raw.relationships,
            pending_reason: None,
        })
    }

    /// Fallback — SLM unavailable or returned invalid JSON.
    /// World still builds, domain model marked pending.
    pub fn pending(reason: &str) -> Self {
        Self {
            status: DomainModelStatus::Pending,
            derived_from_hash: None,
            derived_at: None,
            entities: vec![],
            value_objects: vec![],
            aggregates: vec![],
            relationships: vec![],
            pending_reason: Some(reason.to_string()),
        }
    }
}
