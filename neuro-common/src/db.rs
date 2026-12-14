use anyhow::Result;
use surrealdb::engine::remote::ws::{Client, Ws};
use surrealdb::opt::auth::Root;
use surrealdb::types::{RecordId, RecordIdKey};
use surrealdb::Surreal;
use tracing::{debug, error, info};
use uuid::Uuid;

/// Returns the key of a record id (`table:key`) as a UUID.
///
/// The services create records with the UUID as a string key
/// (`type::record('memory', $id)`), so the key is parsed back from the string.
/// A key stored with SurrealDB's own `uuid` type is accepted as well. Any
/// other key yields `None`.
pub fn record_id_to_uuid(id: &RecordId) -> Option<Uuid> {
    match &id.key {
        RecordIdKey::String(s) => Uuid::parse_str(s).ok(),
        RecordIdKey::Uuid(u) => Some(u.into_inner()),
        _ => None,
    }
}

#[derive(Clone)]
pub struct Database {
    client: Surreal<Client>,
}

impl Database {
    pub async fn connect(url: &str, user: &str, pass: &str, ns: &str, db: &str) -> Result<Self> {
        info!("Connecting to SurrealDB at {}", url);

        let host = url.replace("ws://", "").replace("wss://", "");

        let client = Surreal::new::<Ws>(&host).await?;

        client
            .signin(Root {
                username: user.to_string(),
                password: pass.to_string(),
            })
            .await?;

        client.use_ns(ns).use_db(db).await?;

        info!("Connected to namespace '{}' database '{}'", ns, db);

        Ok(Self { client })
    }

    pub fn client(&self) -> &Surreal<Client> {
        &self.client
    }

    pub async fn initialize_schema(&self, statements: &[&str]) -> Result<()> {
        info!("Initializing database schema...");

        for stmt in statements {
            match self.client.query(*stmt).await {
                Ok(mut response) => {
                    let errors: Vec<surrealdb::Error> =
                        response.take_errors().into_values().collect();
                    for err in &errors {
                        debug!("Schema note: {}", err);
                    }
                }
                Err(e) => {
                    error!("Failed to execute schema: {}", e);
                }
            }
        }

        info!("Database schema initialized");
        Ok(())
    }

    pub async fn health_check(&self) -> Result<bool> {
        let result: Option<String> = self.client.query("RETURN 'healthy'").await?.take(0)?;
        Ok(result.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_id_with_string_uuid_key() {
        let uuid = Uuid::new_v4();
        let id = RecordId::new("memory", uuid.to_string());
        assert_eq!(record_id_to_uuid(&id), Some(uuid));
    }

    #[test]
    fn record_id_with_native_uuid_key() {
        let uuid = Uuid::new_v4();
        let id = RecordId::new("memory", surrealdb::types::Uuid::from(uuid));
        assert_eq!(record_id_to_uuid(&id), Some(uuid));
    }

    #[test]
    fn record_id_with_other_key() {
        assert_eq!(record_id_to_uuid(&RecordId::new("memory", "abc")), None);
        assert_eq!(record_id_to_uuid(&RecordId::new("memory", 7i64)), None);
    }
}
