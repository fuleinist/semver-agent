use std::path::Path;
use crate::core::db::{Database, DbError};
use crate::core::git_repo::{GitRepo, GitError};
use crate::index::scanner::{Scanner, ScanError};
use thiserror::Error;
use serde_json::json;

#[derive(Error, Debug)]
pub enum ScanCommandError {
    #[error("Database error: {0}")]
    Db(#[from] DbError),
    #[error("Git error: {0}")]
    Git(#[from] GitError),
    #[error("Scan error: {0}")]
    Scan(#[from] ScanError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

pub fn run() -> Result<String, ScanCommandError> {
    let db_path = Path::new(".semver-agent.db");

    let db = Database::new(db_path)?;

    let repo = GitRepo::open(Path::new("."))?;
    let head = repo.get_head_commit()?;
    let commit_hash = head.id().to_string();

    db.clear_commit(&commit_hash)?;

    let scanner = Scanner::new();
    let (entities, imports) = scanner.scan_directory(Path::new("."), &["rs", "go", "ts", "tsx", "js", "jsx", "py"])?;

    let count = entities.len();
    for entity in &entities {
        db.insert_entity(entity, &commit_hash)?;
    }
    for edge in &imports {
        db.insert_import(edge, &commit_hash)?;
    }

    db.set_repo_state("last_scan", &chrono::Utc::now().to_rfc3339())?;
    db.set_repo_state("last_commit", &commit_hash)?;

    Ok(json!({
        "status": "scanned",
        "commit": commit_hash,
        "entities_found": count,
        "imports_found": imports.len(),
        "languages": ["rust", "go", "typescript", "javascript", "python"]
    }).to_string())
}