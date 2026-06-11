use std::path::Path;
use crate::core::db::{Database, DbError};
use crate::core::git_repo::{GitRepo, GitError};
use thiserror::Error;
use serde_json::json;

#[derive(Error, Debug)]
pub enum BlameError {
    #[error("Database error: {0}")]
    Db(#[from] DbError),
    #[error("Git error: {0}")]
    Git(#[from] GitError),
    #[error("No history found for {file}:{name}")]
    NotFound { file: String, name: String },
}

pub fn run(file: &str, name: &str, _commit: Option<&str>) -> Result<String, BlameError> {
    let repo = GitRepo::open(Path::new("."))?;
    let db = Database::new(Path::new(".semver-agent.db"))?;

    let normalized_file = file.replace('\\', "/");
    let history = db.get_entity_history(&normalized_file, name)?;
    if history.is_empty() {
        return Err(BlameError::NotFound { file: file.to_string(), name: name.to_string() });
    }

    let mut entries = Vec::new();
    for (commit_hash, _) in &history {
        if let Ok(commit_obj) = repo.get_commit(commit_hash) {
            let (author, email) = repo.get_commit_author(&commit_obj);
            let time = repo.get_commit_time(&commit_obj);
            let summary = repo.get_commit_message(&commit_obj);

            entries.push(json!({
                "commit": commit_hash,
                "author": author,
                "email": email,
                "date": time,
                "summary": summary,
                "file": file,
                "entity": name
            }));
        }
    }

    Ok(json!({
        "file": file,
        "entity": name,
        "history": entries,
        "commit_count": entries.len()
    }).to_string())
}