use anyhow::Result;
use axum::http::header;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::info;

use neuro_common::{db::Database, init_tracing, serve};

mod backend_client;
mod config;
mod handlers;
mod memory_client;
mod models;
mod routes;

pub use backend_client::BackendLlmClient;
pub use config::Config;
pub use memory_client::MemoryClient;

pub struct AppState {
    pub db: Database,
    pub llm_client: BackendLlmClient,
    pub memory_client: MemoryClient,
    pub config: Config,
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing("info,tachikoma_chat=debug");

    info!("Starting Chat service...");

    let config = Config::from_env();
    info!("Backend URL: {}", config.backend_url);

    let db = Database::connect(
        &config.database_url,
        &config.database_user,
        &config.database_pass,
        &config.database_ns,
        &config.database_db,
    )
    .await?;

    let schema = vec![
        "DEFINE TABLE OVERWRITE conversation SCHEMAFULL",
        "DEFINE FIELD OVERWRITE title ON conversation TYPE option<string>",
        "DEFINE FIELD OVERWRITE created_at ON conversation TYPE datetime",
        "DEFINE FIELD OVERWRITE updated_at ON conversation TYPE datetime",
        "DEFINE FIELD OVERWRITE archived ON conversation TYPE bool DEFAULT false",
        "DEFINE FIELD OVERWRITE message_count ON conversation TYPE int DEFAULT 0",
        "DEFINE TABLE OVERWRITE chat_message SCHEMAFULL",
        "DEFINE FIELD OVERWRITE conversation_id ON chat_message TYPE string",
        "DEFINE FIELD OVERWRITE role ON chat_message TYPE string",
        "DEFINE FIELD OVERWRITE content ON chat_message TYPE string",
        "DEFINE FIELD OVERWRITE model ON chat_message TYPE option<string>",
        "DEFINE FIELD OVERWRITE tokens ON chat_message TYPE option<int>",
        "DEFINE FIELD OVERWRITE metadata ON chat_message TYPE object FLEXIBLE",
        "DEFINE FIELD OVERWRITE created_at ON chat_message TYPE datetime",
        "DEFINE INDEX OVERWRITE message_conversation_idx ON chat_message FIELDS conversation_id",
        "DEFINE INDEX OVERWRITE message_created_idx ON chat_message FIELDS created_at",
    ];
    db.initialize_schema(&schema).await?;

    let llm_client = BackendLlmClient::new(&config.backend_url);
    let memory_client = MemoryClient::new(&config.memory_service_url);

    let state = Arc::new(AppState {
        db,
        llm_client,
        memory_client,
        config: config.clone(),
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers([
            header::CONTENT_TYPE,
            header::CACHE_CONTROL,
            header::CONNECTION,
        ]);

    let app = routes::create_router(state)
        .layer(TraceLayer::new_for_http())
        .layer(cors);

    let addr = format!("{}:{}", config.host, config.port);
    serve(&addr, app, "Chat").await?;
    Ok(())
}
