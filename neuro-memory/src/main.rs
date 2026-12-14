use anyhow::Result;
use axum::http::header;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing::info;

use neuro_common::{db::Database, init_tracing, serve};

mod config;
mod handlers;
mod models;
mod routes;

pub use config::Config;

pub struct AppState {
    pub db: Database,
    pub backend_url: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing("info,tachikoma_memory=debug");

    info!("Starting Memory service...");

    let config = Config::from_env();

    let db = Database::connect(
        &config.database_url,
        &config.database_user,
        &config.database_pass,
        &config.database_ns,
        &config.database_db,
    )
    .await?;

    let schema = vec![
        "DEFINE TABLE OVERWRITE memory SCHEMAFULL",
        "DEFINE FIELD OVERWRITE content ON memory TYPE string",
        "DEFINE FIELD OVERWRITE vector ON memory TYPE array<float>",
        "DEFINE FIELD OVERWRITE memory_type ON memory TYPE string",
        "DEFINE FIELD OVERWRITE metadata ON memory TYPE object FLEXIBLE",
        "DEFINE FIELD OVERWRITE created_at ON memory TYPE datetime",
        "DEFINE FIELD OVERWRITE updated_at ON memory TYPE datetime",
        "DEFINE FIELD OVERWRITE access_count ON memory TYPE int DEFAULT 0",
        "DEFINE FIELD OVERWRITE importance_score ON memory TYPE float DEFAULT 0.5",
        "DEFINE INDEX OVERWRITE memory_type_idx ON memory FIELDS memory_type",
        "DEFINE INDEX OVERWRITE memory_created_idx ON memory FIELDS created_at",
        "DEFINE INDEX OVERWRITE memory_importance_idx ON memory FIELDS importance_score",
        "DEFINE TABLE OVERWRITE related_to SCHEMAFULL TYPE RELATION IN memory OUT memory",
        "DEFINE FIELD OVERWRITE in ON related_to TYPE record<memory>",
        "DEFINE FIELD OVERWRITE out ON related_to TYPE record<memory>",
        "DEFINE FIELD OVERWRITE relation_type ON related_to TYPE string",
        "DEFINE FIELD OVERWRITE confidence ON related_to TYPE float DEFAULT 1.0",
        "DEFINE FIELD OVERWRITE created_at ON related_to TYPE datetime",
        "DEFINE FIELD OVERWRITE metadata ON related_to TYPE object FLEXIBLE",
    ];
    db.initialize_schema(&schema).await?;

    let state = Arc::new(AppState {
        db,
        backend_url: config.backend_url.clone(),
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
    serve(&addr, app, "Memory").await?;
    Ok(())
}
