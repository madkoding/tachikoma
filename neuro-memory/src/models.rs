//! =============================================================================
//! Data Models
//! =============================================================================

use chrono::{DateTime, Utc};
use neuro_common::db::record_id_to_uuid;
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, RecordIdKey, SurrealValue};
use uuid::Uuid;

/// Memory types
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum MemoryType {
    Fact,
    Preference,
    Entity,
    Goal,
    Skill,
    Event,
    Opinion,
    Experience,
    Task,
    Episodic,
    Semantic,
    Procedural,
}

impl std::fmt::Display for MemoryType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MemoryType::Fact => write!(f, "fact"),
            MemoryType::Preference => write!(f, "preference"),
            MemoryType::Entity => write!(f, "entity"),
            MemoryType::Goal => write!(f, "goal"),
            MemoryType::Skill => write!(f, "skill"),
            MemoryType::Event => write!(f, "event"),
            MemoryType::Opinion => write!(f, "opinion"),
            MemoryType::Experience => write!(f, "experience"),
            MemoryType::Task => write!(f, "task"),
            MemoryType::Episodic => write!(f, "episodic"),
            MemoryType::Semantic => write!(f, "semantic"),
            MemoryType::Procedural => write!(f, "procedural"),
        }
    }
}

impl std::str::FromStr for MemoryType {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "fact" => Ok(MemoryType::Fact),
            "preference" => Ok(MemoryType::Preference),
            "entity" => Ok(MemoryType::Entity),
            "goal" => Ok(MemoryType::Goal),
            "skill" => Ok(MemoryType::Skill),
            "event" => Ok(MemoryType::Event),
            "opinion" => Ok(MemoryType::Opinion),
            "experience" => Ok(MemoryType::Experience),
            "task" => Ok(MemoryType::Task),
            "episodic" => Ok(MemoryType::Episodic),
            "semantic" => Ok(MemoryType::Semantic),
            "procedural" => Ok(MemoryType::Procedural),
            _ => Err(format!("Unknown memory type: {}", s)),
        }
    }
}

/// Memory metadata
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MemoryMetadata {
    #[serde(default)]
    pub tags: Vec<String>,
    pub source: Option<String>,
    pub language: Option<String>,
    pub confidence: Option<f64>,
    pub conversation_id: Option<String>,
    #[serde(default)]
    pub custom: serde_json::Value,
}

/// Memory node in the knowledge graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub id: Uuid,
    pub content: String,
    pub memory_type: MemoryType,
    #[serde(default)]
    pub vector: Vec<f32>,
    #[serde(default)]
    pub metadata: MemoryMetadata,
    pub importance_score: f64,
    pub access_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Database record for deserialization
#[derive(Debug, Clone, SurrealValue)]
pub struct MemoryRecord {
    pub id: RecordId,
    pub content: String,
    pub memory_type: String,
    #[surreal(default)]
    pub vector: Vec<f32>,
    #[surreal(default)]
    pub metadata: serde_json::Value,
    #[surreal(default = "default_importance")]
    pub importance_score: f64,
    #[surreal(default)]
    pub access_count: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

fn default_importance() -> f64 {
    0.5
}

/// UUID stored as the record key: the nil UUID for a string key that is not a
/// UUID, and a fresh one for any other kind of key (as with surrealdb 1.x).
fn record_key_uuid(id: &RecordId) -> Uuid {
    match &id.key {
        RecordIdKey::String(_) | RecordIdKey::Uuid(_) => record_id_to_uuid(id).unwrap_or_default(),
        _ => Uuid::new_v4(),
    }
}

impl MemoryRecord {
    pub fn into_memory(self) -> Memory {
        let id = record_key_uuid(&self.id);

        let memory_type = self.memory_type.parse().unwrap_or(MemoryType::Fact);
        let metadata: MemoryMetadata = serde_json::from_value(self.metadata).unwrap_or_default();

        Memory {
            id,
            content: self.content,
            memory_type,
            vector: self.vector,
            metadata,
            importance_score: self.importance_score,
            access_count: self.access_count,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

/// Relation between memories
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relation {
    pub from_id: Uuid,
    pub to_id: Uuid,
    pub relation_type: String,
    pub confidence: f64,
    #[serde(default)]
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

/// Database record for relation
#[derive(Debug, Clone, SurrealValue)]
pub struct RelationRecord {
    #[surreal(rename = "in")]
    pub from: RecordId,
    #[surreal(rename = "out")]
    pub to: RecordId,
    #[surreal(default = "default_relation_type")]
    pub relation_type: String,
    #[surreal(default = "default_confidence")]
    pub confidence: f64,
    #[surreal(default)]
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

fn default_relation_type() -> String {
    "related_to".to_string()
}

fn default_confidence() -> f64 {
    1.0
}

impl RelationRecord {
    pub fn into_relation(self) -> Relation {
        let from_id = record_key_uuid(&self.from);
        let to_id = record_key_uuid(&self.to);

        Relation {
            from_id,
            to_id,
            relation_type: self.relation_type,
            confidence: self.confidence,
            metadata: self.metadata,
            created_at: self.created_at,
        }
    }
}

// ============================================================================
// Request/Response DTOs
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct CreateMemoryRequest {
    pub content: String,
    pub memory_type: Option<String>,
    pub metadata: Option<MemoryMetadata>,
    pub importance_score: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateMemoryRequest {
    pub content: Option<String>,
    pub memory_type: Option<String>,
    pub metadata: Option<MemoryMetadata>,
    pub importance_score: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct SearchMemoriesRequest {
    pub query: String,
    pub limit: Option<usize>,
    pub threshold: Option<f64>,
    pub memory_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SearchResult {
    pub memory: Memory,
    pub similarity: f64,
}

#[derive(Debug, Deserialize)]
pub struct CreateRelationRequest {
    pub from_id: Uuid,
    pub to_id: Uuid,
    pub relation_type: String,
    pub confidence: Option<f64>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct GraphStats {
    pub total_memories: usize,
    pub total_relations: usize,
    pub memories_by_type: std::collections::HashMap<String, usize>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn sample_memory() -> Memory {
        Memory {
            id: Uuid::new_v4(),
            content: "hello".to_string(),
            memory_type: MemoryType::Fact,
            vector: vec![0.1, 0.2],
            metadata: MemoryMetadata::default(),
            importance_score: 0.8,
            access_count: 0,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn memory_serde_roundtrip() {
        let m = sample_memory();
        let json = serde_json::to_string(&m).unwrap();
        let back: Memory = serde_json::from_str(&json).unwrap();
        assert_eq!(m.id, back.id);
        assert_eq!(m.memory_type, back.memory_type);
        assert_eq!(m.importance_score, back.importance_score);
    }

    #[test]
    fn memory_type_from_str_and_display() {
        let t: MemoryType = "preference".parse().unwrap();
        assert_eq!(t, MemoryType::Preference);
        assert_eq!(MemoryType::Fact.to_string(), "fact");
        assert!("bad".parse::<MemoryType>().is_err());
    }

    #[test]
    fn memory_type_serde_snake_case() {
        let json = serde_json::to_string(&MemoryType::Episodic).unwrap();
        assert_eq!(json, "\"episodic\"");
        let back: MemoryType = serde_json::from_str("\"semantic\"").unwrap();
        assert_eq!(back, MemoryType::Semantic);
    }

    #[test]
    fn relation_record_defaults_deserialize() {
        let nil = "00000000-0000-0000-0000-000000000000";
        let mut obj = surrealdb::types::Object::new();
        obj.insert("in", RecordId::new("m", nil));
        obj.insert("out", RecordId::new("m", nil));
        obj.insert(
            "created_at",
            "2024-01-01T00:00:00Z".parse::<DateTime<Utc>>().unwrap(),
        );
        let rec = RelationRecord::from_value(surrealdb::types::Value::Object(obj)).unwrap();
        assert_eq!(rec.relation_type, "related_to");
        assert_eq!(rec.confidence, 1.0);
        let relation = rec.into_relation();
        assert_eq!(relation.from_id, Uuid::nil());
        assert_eq!(relation.to_id, Uuid::nil());
    }

    #[test]
    fn memory_record_keeps_uuid_key() {
        let id = Uuid::new_v4();
        let now = Utc::now();
        let mut obj = surrealdb::types::Object::new();
        obj.insert("id", RecordId::new("memory", id.to_string()));
        obj.insert("content", "hola");
        obj.insert("memory_type", "preference");
        obj.insert("created_at", now);
        obj.insert("updated_at", now);
        let memory = MemoryRecord::from_value(surrealdb::types::Value::Object(obj))
            .unwrap()
            .into_memory();
        assert_eq!(memory.id, id);
        assert_eq!(memory.memory_type, MemoryType::Preference);
        assert_eq!(memory.importance_score, 0.5);
        assert_eq!(memory.access_count, 0);
        assert!(memory.vector.is_empty());
    }

    #[test]
    fn memory_metadata_default() {
        let m = MemoryMetadata::default();
        assert!(m.tags.is_empty());
        assert!(m.source.is_none());
        assert_eq!(m.custom, serde_json::Value::Null);
    }
}
