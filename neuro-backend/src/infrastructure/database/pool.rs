//! =============================================================================
//! Database Connection Pool
//! =============================================================================
//! Manages SurrealDB connections and initialization.
//! =============================================================================

use anyhow::Result;
use surrealdb::engine::remote::ws::{Client, Ws};
use surrealdb::opt::auth::Root;
use surrealdb::Surreal;
use tracing::{debug, error, info};

use crate::infrastructure::config::DatabaseConfig;

/// =============================================================================
/// DatabasePool - SurrealDB Connection Manager
/// =============================================================================
/// Manages the SurrealDB client connection and provides access to the database.
/// Handles connection initialization, authentication, and schema setup.
/// =============================================================================
#[derive(Clone)]
pub struct DatabasePool {
    /// The SurrealDB client
    client: Surreal<Client>,
}

impl DatabasePool {
    /// =========================================================================
    /// Create a new database connection pool
    /// =========================================================================
    /// Connects to SurrealDB, authenticates, and initializes the schema.
    ///
    /// # Arguments
    ///
    /// * `config` - Database configuration
    ///
    /// # Returns
    ///
    /// * `Ok(DatabasePool)` - Connected pool
    /// * `Err` - If connection fails
    /// =========================================================================
    pub async fn new(config: &DatabaseConfig) -> Result<Self> {
        info!("Connecting to SurrealDB at {}", config.url);

        // Extract host from URL (remove ws:// prefix if present)
        let host = config
            .url
            .strip_prefix("ws://")
            .or_else(|| config.url.strip_prefix("wss://"))
            .unwrap_or(&config.url);

        // Connect to SurrealDB
        let client = Surreal::new::<Ws>(host).await?;

        // Authenticate
        client
            .signin(Root {
                username: config.username.clone(),
                password: config.password.clone(),
            })
            .await?;

        debug!("Authenticated with SurrealDB");

        // Select namespace and database
        client
            .use_ns(&config.namespace)
            .use_db(&config.database)
            .await?;

        info!(
            "🗄️ Selected namespace '{}' and database '{}'",
            config.namespace, config.database
        );

        let pool = Self { client };

        // Initialize schema
        pool.initialize_schema().await?;

        Ok(pool)
    }

    /// =========================================================================
    /// Get the SurrealDB client
    /// =========================================================================
    /// Returns a reference to the underlying client for direct queries.
    /// =========================================================================
    pub fn client(&self) -> &Surreal<Client> {
        &self.client
    }

    /// =========================================================================
    /// Initialize database schema
    /// =========================================================================
    /// Creates necessary tables, indexes, and graph structures.
    /// This is idempotent and can be called multiple times safely.
    /// =========================================================================
    async fn initialize_schema(&self) -> Result<()> {
        info!("Initializing database schema...");

        // Define schema statements separately for better error handling
        let statements = vec![
            // =====================================================================
            // Memory tables
            // =====================================================================
            "DEFINE TABLE OVERWRITE memory SCHEMAFULL",
            "DEFINE FIELD OVERWRITE content ON memory TYPE string",
            "DEFINE FIELD OVERWRITE vector ON memory TYPE array<float>",
            "DEFINE FIELD OVERWRITE memory_type ON memory TYPE string",
            "DEFINE FIELD OVERWRITE metadata ON memory TYPE object FLEXIBLE",
            "DEFINE FIELD OVERWRITE created_at ON memory TYPE datetime",
            "DEFINE FIELD OVERWRITE updated_at ON memory TYPE datetime",
            "DEFINE FIELD OVERWRITE access_count ON memory TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE importance_score ON memory TYPE float DEFAULT 0.5",
            // Memory indexes
            "DEFINE INDEX OVERWRITE memory_type_idx ON memory FIELDS memory_type",
            "DEFINE INDEX OVERWRITE memory_created_idx ON memory FIELDS created_at",
            "DEFINE INDEX OVERWRITE memory_importance_idx ON memory FIELDS importance_score",
            // Relation tables
            "DEFINE TABLE OVERWRITE related_to SCHEMAFULL TYPE RELATION IN memory OUT memory",
            "DEFINE FIELD OVERWRITE in ON related_to TYPE record<memory>",
            "DEFINE FIELD OVERWRITE out ON related_to TYPE record<memory>",
            "DEFINE FIELD OVERWRITE confidence ON related_to TYPE float DEFAULT 1.0",
            "DEFINE FIELD OVERWRITE created_at ON related_to TYPE datetime",
            "DEFINE FIELD OVERWRITE metadata ON related_to TYPE object FLEXIBLE",

            // =====================================================================
            // Chat/Conversation tables
            // =====================================================================
            "DEFINE TABLE OVERWRITE conversation SCHEMAFULL",
            "DEFINE FIELD OVERWRITE title ON conversation TYPE option<string>",
            "DEFINE FIELD OVERWRITE created_at ON conversation TYPE datetime",
            "DEFINE FIELD OVERWRITE updated_at ON conversation TYPE datetime",
            "DEFINE FIELD OVERWRITE archived ON conversation TYPE bool DEFAULT false",
            // Chat message table
            "DEFINE TABLE OVERWRITE chat_message SCHEMAFULL",
            "DEFINE FIELD OVERWRITE conversation_id ON chat_message TYPE string",
            "DEFINE FIELD OVERWRITE role ON chat_message TYPE string",
            "DEFINE FIELD OVERWRITE content ON chat_message TYPE string",
            "DEFINE FIELD OVERWRITE metadata ON chat_message TYPE object FLEXIBLE",
            "DEFINE FIELD OVERWRITE created_at ON chat_message TYPE datetime",
            "DEFINE INDEX OVERWRITE message_conversation_idx ON chat_message FIELDS conversation_id",

            // =====================================================================
            // Checklist tables
            // =====================================================================
            "DEFINE TABLE OVERWRITE checklist SCHEMAFULL",
            "DEFINE FIELD OVERWRITE title ON TABLE checklist TYPE string",
            "DEFINE FIELD OVERWRITE description ON TABLE checklist TYPE option<string>",
            "DEFINE FIELD OVERWRITE priority ON TABLE checklist TYPE int DEFAULT 3",
            "DEFINE FIELD OVERWRITE due_date ON TABLE checklist TYPE option<datetime>",
            "DEFINE FIELD OVERWRITE notification_interval ON TABLE checklist TYPE option<int>",
            "DEFINE FIELD OVERWRITE last_reminded ON TABLE checklist TYPE option<datetime>",
            "DEFINE FIELD OVERWRITE is_archived ON TABLE checklist TYPE bool DEFAULT false",
            "DEFINE FIELD OVERWRITE created_at ON TABLE checklist TYPE datetime DEFAULT time::now()",
            "DEFINE FIELD OVERWRITE updated_at ON TABLE checklist TYPE datetime DEFAULT time::now()",
            // Checklist item table
            "DEFINE TABLE OVERWRITE checklist_item SCHEMAFULL",
            "DEFINE FIELD OVERWRITE checklist_id ON TABLE checklist_item TYPE string",
            "DEFINE FIELD OVERWRITE content ON TABLE checklist_item TYPE string",
            "DEFINE FIELD OVERWRITE is_completed ON TABLE checklist_item TYPE bool DEFAULT false",
            "DEFINE FIELD OVERWRITE completed_at ON TABLE checklist_item TYPE option<datetime>",
            "DEFINE FIELD OVERWRITE item_order ON TABLE checklist_item TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE created_at ON TABLE checklist_item TYPE datetime DEFAULT time::now()",
            "DEFINE INDEX OVERWRITE idx_item_checklist ON TABLE checklist_item COLUMNS checklist_id",

            // =====================================================================
            // Music tables
            // =====================================================================
            "DEFINE TABLE OVERWRITE playlist SCHEMAFULL",
            "DEFINE FIELD OVERWRITE name ON TABLE playlist TYPE string",
            "DEFINE FIELD OVERWRITE description ON TABLE playlist TYPE option<string>",
            "DEFINE FIELD OVERWRITE cover_url ON TABLE playlist TYPE option<string>",
            "DEFINE FIELD OVERWRITE is_suggestions ON TABLE playlist TYPE bool DEFAULT false",
            "DEFINE FIELD OVERWRITE is_favorites ON TABLE playlist TYPE bool DEFAULT false",
            "DEFINE FIELD OVERWRITE last_suggestions_update ON TABLE playlist TYPE option<datetime>",
            "DEFINE FIELD OVERWRITE shuffle ON TABLE playlist TYPE bool DEFAULT false",
            "DEFINE FIELD OVERWRITE repeat_mode ON TABLE playlist TYPE string DEFAULT 'off'",
            "DEFINE FIELD OVERWRITE song_count ON TABLE playlist TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE total_duration ON TABLE playlist TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE created_at ON TABLE playlist TYPE datetime DEFAULT time::now()",
            "DEFINE FIELD OVERWRITE updated_at ON TABLE playlist TYPE datetime DEFAULT time::now()",
            // Song table
            "DEFINE TABLE OVERWRITE song SCHEMAFULL",
            "DEFINE FIELD OVERWRITE playlist_id ON TABLE song TYPE string",
            "DEFINE FIELD OVERWRITE youtube_id ON TABLE song TYPE string",
            "DEFINE FIELD OVERWRITE youtube_url ON TABLE song TYPE string",
            "DEFINE FIELD OVERWRITE title ON TABLE song TYPE string",
            "DEFINE FIELD OVERWRITE artist ON TABLE song TYPE option<string>",
            "DEFINE FIELD OVERWRITE album ON TABLE song TYPE option<string>",
            "DEFINE FIELD OVERWRITE duration ON TABLE song TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE cover_url ON TABLE song TYPE option<string>",
            "DEFINE FIELD OVERWRITE thumbnail_url ON TABLE song TYPE option<string>",
            "DEFINE FIELD OVERWRITE song_order ON TABLE song TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE play_count ON TABLE song TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE is_liked ON TABLE song TYPE bool DEFAULT false",
            "DEFINE FIELD OVERWRITE last_played ON TABLE song TYPE option<datetime>",
            "DEFINE FIELD OVERWRITE created_at ON TABLE song TYPE datetime DEFAULT time::now()",
            // Listening history
            "DEFINE TABLE OVERWRITE listening_history SCHEMAFULL",
            "DEFINE FIELD OVERWRITE song_id ON TABLE listening_history TYPE string",
            "DEFINE FIELD OVERWRITE youtube_id ON TABLE listening_history TYPE string",
            "DEFINE FIELD OVERWRITE title ON TABLE listening_history TYPE string",
            "DEFINE FIELD OVERWRITE artist ON TABLE listening_history TYPE option<string>",
            "DEFINE FIELD OVERWRITE listened_at ON TABLE listening_history TYPE datetime DEFAULT time::now()",
            // Equalizer settings
            "DEFINE TABLE OVERWRITE equalizer_settings SCHEMAFULL",
            "DEFINE FIELD OVERWRITE enabled ON TABLE equalizer_settings TYPE bool DEFAULT true",
            "DEFINE FIELD OVERWRITE preset ON TABLE equalizer_settings TYPE option<string>",
            "DEFINE FIELD OVERWRITE bands ON TABLE equalizer_settings TYPE array DEFAULT [0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]",

            // =====================================================================
            // Kanban tables
            // =====================================================================
            "DEFINE TABLE OVERWRITE kanban_board SCHEMAFULL",
            "DEFINE FIELD OVERWRITE name ON TABLE kanban_board TYPE string",
            "DEFINE FIELD OVERWRITE description ON TABLE kanban_board TYPE option<string>",
            "DEFINE FIELD OVERWRITE color ON TABLE kanban_board TYPE option<string>",
            "DEFINE FIELD OVERWRITE is_archived ON TABLE kanban_board TYPE bool DEFAULT false",
            "DEFINE FIELD OVERWRITE created_at ON TABLE kanban_board TYPE datetime DEFAULT time::now()",
            "DEFINE FIELD OVERWRITE updated_at ON TABLE kanban_board TYPE datetime DEFAULT time::now()",
            // Kanban column table
            "DEFINE TABLE OVERWRITE kanban_column SCHEMAFULL",
            "DEFINE FIELD OVERWRITE board_id ON TABLE kanban_column TYPE string",
            "DEFINE FIELD OVERWRITE name ON TABLE kanban_column TYPE string",
            "DEFINE FIELD OVERWRITE color ON TABLE kanban_column TYPE option<string>",
            "DEFINE FIELD OVERWRITE wip_limit ON TABLE kanban_column TYPE option<int>",
            "DEFINE FIELD OVERWRITE column_order ON TABLE kanban_column TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE created_at ON TABLE kanban_column TYPE datetime DEFAULT time::now()",
            "DEFINE FIELD OVERWRITE updated_at ON TABLE kanban_column TYPE datetime DEFAULT time::now()",
            "DEFINE INDEX OVERWRITE idx_column_board ON TABLE kanban_column COLUMNS board_id",
            // Kanban card table
            "DEFINE TABLE OVERWRITE kanban_card SCHEMAFULL",
            "DEFINE FIELD OVERWRITE column_id ON TABLE kanban_card TYPE string",
            "DEFINE FIELD OVERWRITE title ON TABLE kanban_card TYPE string",
            "DEFINE FIELD OVERWRITE description ON TABLE kanban_card TYPE option<string>",
            "DEFINE FIELD OVERWRITE color ON TABLE kanban_card TYPE option<string>",
            "DEFINE FIELD OVERWRITE labels ON TABLE kanban_card TYPE array DEFAULT []",
            "DEFINE FIELD OVERWRITE due_date ON TABLE kanban_card TYPE option<datetime>",
            "DEFINE FIELD OVERWRITE card_order ON TABLE kanban_card TYPE int DEFAULT 0",
            "DEFINE FIELD OVERWRITE created_at ON TABLE kanban_card TYPE datetime DEFAULT time::now()",
            "DEFINE FIELD OVERWRITE updated_at ON TABLE kanban_card TYPE datetime DEFAULT time::now()",
            "DEFINE INDEX OVERWRITE idx_card_column ON TABLE kanban_card COLUMNS column_id",
        ];

        for (i, stmt) in statements.iter().enumerate() {
            debug!(
                "📝 Executing schema statement {}/{}: {}",
                i + 1,
                statements.len(),
                stmt
            );
            match self.client.query(*stmt).await {
                Ok(mut response) => {
                    let errors: Vec<surrealdb::Error> =
                        response.take_errors().into_values().collect();
                    if !errors.is_empty() {
                        for err in &errors {
                            error!("❌ Schema error for '{}': {}", stmt, err);
                        }
                    } else {
                        debug!("✅ Success: {}", stmt);
                    }
                }
                Err(e) => {
                    error!("❌ Failed to execute '{}': {}", stmt, e);
                }
            }
        }

        // Run migrations to fix existing data BEFORE creating indexes
        let migrations = [
            // Set default is_liked for songs that don't have it
            "UPDATE song SET is_liked = false WHERE is_liked = NONE",
            // Set default is_favorites for playlists that don't have it
            "UPDATE playlist SET is_favorites = false WHERE is_favorites = NONE",
            // Set default is_suggestions for playlists that don't have it
            "UPDATE playlist SET is_suggestions = false WHERE is_suggestions = NONE",
        ];

        for migration in migrations.iter() {
            debug!("🔄 Running migration: {}", migration);
            if let Err(e) = self.client.query(*migration).await {
                error!("❌ Migration failed '{}': {}", migration, e);
            }
        }

        // Create indexes AFTER migrations have fixed the data
        let indexes = [
            "DEFINE INDEX OVERWRITE idx_song_playlist ON TABLE song COLUMNS playlist_id",
            "DEFINE INDEX OVERWRITE idx_song_liked ON TABLE song COLUMNS is_liked",
        ];

        for idx in indexes.iter() {
            debug!("📇 Creating index: {}", idx);
            if let Err(e) = self.client.query(*idx).await {
                error!("❌ Index creation failed '{}': {}", idx, e);
            }
        }

        info!("Database schema initialized successfully");

        Ok(())
    }

    /// =========================================================================
    /// Health check
    /// =========================================================================
    /// Verifies database connectivity.
    /// =========================================================================
    pub async fn health_check(&self) -> Result<bool> {
        let result: Option<String> = self.client.query("RETURN 'healthy'").await?.take(0)?;

        Ok(result.is_some())
    }
}
