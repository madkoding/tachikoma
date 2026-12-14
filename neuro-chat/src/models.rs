//! =============================================================================
//! Data Models
//! =============================================================================

use chrono::{DateTime, Utc};
use neuro_common::db::record_id_to_uuid;
use serde::{Deserialize, Serialize};
use surrealdb::types::{RecordId, RecordIdKey, SurrealValue};
use uuid::Uuid;

// ============================================================================
// Conversation Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversation {
    pub id: Uuid,
    pub title: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub archived: bool,
    pub message_count: i32,
}

#[derive(Debug, Clone, SurrealValue)]
pub struct ConversationRecord {
    pub id: RecordId,
    pub title: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    #[surreal(default)]
    pub archived: bool,
    #[surreal(default)]
    pub message_count: i32,
}

/// UUID stored as the record key: the nil UUID for a string key that is not a
/// UUID, and a fresh one for any other kind of key (as with surrealdb 1.x).
fn record_key_uuid(id: &RecordId) -> Uuid {
    match &id.key {
        RecordIdKey::String(_) | RecordIdKey::Uuid(_) => record_id_to_uuid(id).unwrap_or_default(),
        _ => Uuid::new_v4(),
    }
}

impl ConversationRecord {
    pub fn into_conversation(self) -> Conversation {
        let id = record_key_uuid(&self.id);
        Conversation {
            id,
            title: self.title,
            created_at: self.created_at,
            updated_at: self.updated_at,
            archived: self.archived,
            message_count: self.message_count,
        }
    }
}

// ============================================================================
// Message Models
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum MessageRole {
    User,
    Assistant,
    System,
}

impl std::fmt::Display for MessageRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MessageRole::User => write!(f, "user"),
            MessageRole::Assistant => write!(f, "assistant"),
            MessageRole::System => write!(f, "system"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub role: MessageRole,
    pub content: String,
    pub model: Option<String>,
    pub tokens: Option<i32>,
    #[serde(default)]
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, SurrealValue)]
pub struct ChatMessageRecord {
    pub id: RecordId,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub model: Option<String>,
    pub tokens: Option<i32>,
    #[surreal(default)]
    pub metadata: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

impl ChatMessageRecord {
    pub fn into_message(self) -> ChatMessage {
        let id = record_key_uuid(&self.id);
        let conversation_id = Uuid::parse_str(&self.conversation_id).unwrap_or_default();
        let role = match self.role.as_str() {
            "user" => MessageRole::User,
            "assistant" => MessageRole::Assistant,
            "system" => MessageRole::System,
            _ => MessageRole::User,
        };
        ChatMessage {
            id,
            conversation_id,
            role,
            content: self.content,
            model: self.model,
            tokens: self.tokens,
            metadata: self.metadata,
            created_at: self.created_at,
        }
    }
}

// ============================================================================
// Request/Response DTOs
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct SendMessageRequest {
    pub message: String,
    pub conversation_id: Option<Uuid>,
    pub model: Option<String>,
    /// Optional agent persona / system prompt. Falls back to the default when absent.
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub include_memories: bool,
}

#[derive(Debug, Serialize)]
pub struct SendMessageResponse {
    pub content: String,
    pub conversation_id: Uuid,
    pub message_id: Uuid,
    pub model: String,
    pub tokens_prompt: i32,
    pub tokens_completion: i32,
    pub processing_time_ms: u64,
}

#[derive(Debug, Serialize)]
pub struct ConversationWithMessages {
    #[serde(flatten)]
    pub conversation: Conversation,
    pub messages: Vec<ChatMessage>,
}

// ============================================================================
// Ollama Models
// ============================================================================
// Memory Models (for client calls)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySearchResult {
    pub memory: Memory,
    pub similarity: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Memory {
    pub id: Uuid,
    pub content: String,
    pub memory_type: String,
    pub importance_score: f64,
}

#[derive(Debug, Serialize)]
pub struct MemorySearchRequest {
    pub query: String,
    pub limit: Option<usize>,
    pub threshold: Option<f64>,
}

// ============================================================================
// Speculative Decoding Models
// ============================================================================

/// Request for speculative streaming chat
/// Models are optional - backend uses tier defaults (Light=draft, Standard=target)
#[derive(Debug, Deserialize)]
pub struct SpeculativeMessageRequest {
    pub message: String,
    pub conversation_id: Option<Uuid>,
    #[serde(default)]
    pub include_memories: bool,
    /// Override the agent persona / system prompt.
    pub system_prompt: Option<String>,
    /// Override draft model (small/fast) - defaults to Light tier
    pub draft_model: Option<String>,
    /// Override target model (large/accurate) - defaults to Standard tier
    pub target_model: Option<String>,
    /// Number of tokens to generate speculatively (default: 5)
    pub lookahead: Option<usize>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn sample_conversation() -> Conversation {
        Conversation {
            id: Uuid::new_v4(),
            title: Some("Test".to_string()),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            archived: false,
            message_count: 0,
        }
    }

    fn sample_message(conversation_id: Uuid) -> ChatMessage {
        ChatMessage {
            id: Uuid::new_v4(),
            conversation_id,
            role: MessageRole::User,
            content: "hello".to_string(),
            model: None,
            tokens: None,
            metadata: serde_json::Value::Null,
            created_at: Utc::now(),
        }
    }

    #[test]
    fn conversation_serde_roundtrip() {
        let c = sample_conversation();
        let json = serde_json::to_string(&c).unwrap();
        let back: Conversation = serde_json::from_str(&json).unwrap();
        assert_eq!(c.id, back.id);
        assert_eq!(c.title, back.title);
        assert_eq!(c.message_count, back.message_count);
    }

    #[test]
    fn message_role_serde_lowercase() {
        let json = serde_json::to_string(&MessageRole::Assistant).unwrap();
        assert_eq!(json, "\"assistant\"");
        let back: MessageRole = serde_json::from_str("\"user\"").unwrap();
        assert_eq!(back, MessageRole::User);
    }

    #[test]
    fn message_role_display() {
        assert_eq!(MessageRole::User.to_string(), "user");
        assert_eq!(MessageRole::System.to_string(), "system");
    }

    #[test]
    fn chat_message_serde_roundtrip() {
        let msg = sample_message(Uuid::new_v4());
        let json = serde_json::to_string(&msg).unwrap();
        let back: ChatMessage = serde_json::from_str(&json).unwrap();
        assert_eq!(msg.id, back.id);
        assert_eq!(msg.role, back.role);
        assert_eq!(msg.content, back.content);
    }

    #[test]
    fn send_message_request_defaults() {
        let json = r#"{"message":"hi"}"#;
        let req: SendMessageRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.message, "hi");
        assert!(!req.include_memories);
        assert!(req.conversation_id.is_none());
    }
}
