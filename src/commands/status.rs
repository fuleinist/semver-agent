use std::path::Path;
use crate::core::db::{Database, DbError};
use thiserror::Error;
use serde_json::json;

#[derive(Error, Debug)]
pub enum StatusError {
    #[error("Database error: {0}")]
    Db(#[from] DbError),
}

pub fn run() -> Result<String, StatusError> {
    let db = Database::new(Path::new(".semver-agent.db"))?;

    let last_commit = db.get_repo_state("last_commit")?;
    let last_scan = db.get_repo_state("last_scan")?;
    let version = db.get_repo_state("version")?;
    let initialized_at = db.get_repo_state("initialized_at")?;

    let entity_count = db.count_entities()?;
    let commit_count = db.count_commits()?;

    Ok(json!({
        "initialized": initialized_at.is_some(),
        "initialized_at": initialized_at,
        "version": version,
        "last_commit": last_commit,
        "last_scan": last_scan,
        "total_entities": entity_count,
        "indexed_commits": commit_count,
        "languages": ["rust", "go", "typescript", "javascript", "python"],
        "db_path": ".semver-agent.db"
    }).to_string())
}