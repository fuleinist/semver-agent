use std::path::Path;
use crate::core::db::{Database, DbError};
use crate::core::git_repo::{GitRepo, GitError};
use crate::index::differ::Differ;
use thiserror::Error;
use serde_json::json;

#[derive(Error, Debug)]
pub enum DiffError {
    #[error("Database error: {0}")]
    Db(#[from] DbError),
    #[error("Git error: {0}")]
    Git(#[from] GitError),
}

pub fn run(from: &str, to: &str) -> Result<String, DiffError> {
    let repo = GitRepo::open(Path::new("."))?;
    let db = Database::new(Path::new(".semver-agent.db"))?;

    let from_commit = repo.get_commit(from)?;
    let to_commit = repo.get_commit(to)?;

    let from_hash = from_commit.id().to_string();
    let to_hash = to_commit.id().to_string();

    let from_entities = db.get_entities_at_commit(&from_hash)?;
    let to_entities = db.get_entities_at_commit(&to_hash)?;

    let changes = Differ::diff_entities(&from_entities, &to_entities);

    let mut added = Vec::new();
    let mut removed = Vec::new();
    let mut modified = Vec::new();

    for change in changes {
        let c = json!({
            "entity_name": change.entity.entity_name,
            "file_path": change.entity.file_path,
            "start_line": change.entity.start_line,
            "end_line": change.entity.end_line,
            "entity_type": change.entity.entity_type.to_string(),
        });
        match change.change_type {
            crate::core::entities::ChangeType::Added => added.push(c),
            crate::core::entities::ChangeType::Removed => removed.push(c),
            crate::core::entities::ChangeType::Modified => modified.push(c),
        }
    }

    Ok(json!({
        "from_commit": from_hash,
        "to_commit": to_hash,
        "added": added,
        "removed": removed,
        "modified": modified,
        "summary": {
            "added_count": added.len(),
            "removed_count": removed.len(),
            "modified_count": modified.len()
        }
    }).to_string())
}