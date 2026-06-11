use std::path::Path;
use crate::core::db::{Database, DbError};
use crate::core::git_repo::{GitRepo, GitError};
use crate::core::impact::ImpactAnalyzer;
use crate::index::differ::Differ;
use thiserror::Error;
use serde_json::json;

#[derive(Error, Debug)]
pub enum TestImpactError {
    #[error("Database error: {0}")]
    Db(#[from] DbError),
    #[error("Git error: {0}")]
    Git(#[from] GitError),
}

pub fn run(commit: &str) -> Result<String, TestImpactError> {
    let repo = GitRepo::open(Path::new("."))?;
    let db = Database::new(Path::new(".semver-agent.db"))?;

    let commit_obj = repo.get_commit(commit)?;
    let parent = repo.get_parent_commit(&commit_obj)?;

    let commit_hash = commit_obj.id().to_string();
    let parent_hash = parent.as_ref().map(|p| p.id().to_string());

    let current_entities = db.get_entities_at_commit(&commit_hash)?;

    let changed_entities = if let Some(parent_commit) = parent {
        let parent_hash = parent_commit.id().to_string();
        let parent_entities = db.get_entities_at_commit(&parent_hash)?;
        let diff = Differ::diff_entities(&parent_entities, &current_entities);
        diff.into_iter().map(|c| c.entity).collect()
    } else {
        current_entities.clone()
    };

    let affected_tests = ImpactAnalyzer::find_test_impact(&changed_entities, &current_entities);

    let test_files = affected_tests.iter().map(|t| {
        json!({
            "file": t.file_path,
            "name": t.entity_name,
            "type": t.entity_type.to_string()
        })
    }).collect::<Vec<_>>();

    Ok(json!({
        "commit": commit_hash,
        "parent_commit": parent_hash,
        "changed_entities_count": changed_entities.len(),
        "affected_tests": test_files,
        "affected_test_count": test_files.len()
    }).to_string())
}