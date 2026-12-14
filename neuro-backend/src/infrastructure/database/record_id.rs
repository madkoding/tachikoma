//! =============================================================================
//! Record id helpers
//! =============================================================================
//! The repositories create every record with the entity's UUID as a string key
//! (`table:⟨uuid⟩`). These helpers turn a SurrealDB record id back into the UUID.
//! =============================================================================

use surrealdb::types::{RecordId, RecordIdKey};
use uuid::Uuid;

/// Returns the key of a record id as a UUID.
///
/// A string key is parsed as a UUID, and a key stored with SurrealDB's own
/// `uuid` type is returned as is. Any other key yields `None`.
pub(crate) fn record_id_to_uuid(id: &RecordId) -> Option<Uuid> {
    match &id.key {
        RecordIdKey::String(s) => Uuid::parse_str(s).ok(),
        RecordIdKey::Uuid(u) => Some(u.into_inner()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn string_uuid_key() {
        let uuid = Uuid::new_v4();
        let id = RecordId::new("song", uuid.to_string());
        assert_eq!(record_id_to_uuid(&id), Some(uuid));
    }

    #[test]
    fn native_uuid_key() {
        let uuid = Uuid::new_v4();
        let id = RecordId::new("song", surrealdb::types::Uuid::from(uuid));
        assert_eq!(record_id_to_uuid(&id), Some(uuid));
    }

    #[test]
    fn other_keys() {
        assert_eq!(
            record_id_to_uuid(&RecordId::new("song", "not-a-uuid")),
            None
        );
        assert_eq!(record_id_to_uuid(&RecordId::new("song", 1i64)), None);
    }
}
