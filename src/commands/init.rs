use std::path::Path;
use crate::core::db::{Database, DbError};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum InitError {
    #[error("Database error: {0}")]
    Db(#[from] DbError),
    #[error("Already initialized (use --force to reinit)")]
    AlreadyInitialized,
}

pub fn run(force: bool) -> Result<String, InitError> {
    let db_path = Path::new(".semver-agent.db");

    if db_path.exists() && !force {
        return Err(InitError::AlreadyInitialized);
    }

    let db = Database::new(db_path)?;
    db.init_schema()?;
    db.set_repo_state("version", "0.1.0")?;
    db.set_repo_state("initialized_at", &chrono::Utc::now().to_rfc3339())?;

    Ok(serde_json::json!({
        "status": "initialized",
        "db_path": ".semver-agent.db",
        "version": "0.1.0"
    }).to_string())
}