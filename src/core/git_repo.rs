use git2::{Repository, Commit, DiffOptions, Oid};
use thiserror::Error;
use std::path::Path;

#[derive(Error, Debug)]
pub enum GitError {
    #[error("Git error: {0}")]
    Git(#[from] git2::Error),
    #[error("Not a git repository: {0}")]
    NotRepo(String),
    #[error("Commit not found: {0}")]
    CommitNotFound(String),
}

pub struct GitRepo {
    repo: Repository,
}

impl GitRepo {
    pub fn open(path: &Path) -> Result<Self, GitError> {
        let repo = Repository::discover(path).map_err(|_| GitError::NotRepo(path.display().to_string()))?;
        Ok(Self { repo })
    }

    pub fn get_commit(&self, oid: &str) -> Result<Commit, GitError> {
        let oid = Oid::from_str(oid).map_err(|_| GitError::CommitNotFound(oid.to_string()))?;
        self.repo.find_commit(oid).map_err(|_| GitError::CommitNotFound(oid.to_string()))
    }

    pub fn get_head_commit(&self) -> Result<Commit, GitError> {
        let head = self.repo.head()?;
        Ok(head.peel_to_commit()?)
    }

    pub fn get_file_at_commit(&self, commit: &Commit, file_path: &str) -> Result<String, GitError> {
        let tree = commit.tree()?;
        let entry = tree.get_path(std::path::Path::new(file_path))
            .map_err(|_| GitError::CommitNotFound(format!("{} at {}", file_path, commit.id())))?;
        let blob = self.repo.find_blob(entry.id())?;
        Ok(String::from_utf8_lossy(blob.content()).to_string())
    }

    pub fn get_parent_oid(&self, commit: &Commit) -> Option<Oid> {
        commit.parent_ids().next()
    }

    pub fn get_parent_commit(&self, commit: &Commit) -> Result<Option<Commit>, GitError> {
        if let Some(parent_id) = self.get_parent_oid(commit) {
            Ok(Some(self.repo.find_commit(parent_id)?))
        } else {
            Ok(None)
        }
    }

    pub fn diff_commits(&self, from: &Commit, to: &Commit) -> Result<Vec<DiffFile>, GitError> {
        let mut opts = DiffOptions::new();
        let diff = self.repo.diff_tree_to_tree(
            Some(&from.tree()?),
            Some(&to.tree()?),
            Some(&mut opts),
        )?;

        let mut files = Vec::new();
        diff.foreach(
            &mut |delta, _| {
                let path = match delta.new_file().path() {
                    Some(p) => p.to_string_lossy().to_string(),
                    None => return true,
                };
                files.push(DiffFile {
                    path,
                    old_id: delta.old_file().id().to_string(),
                    new_id: delta.new_file().id().to_string(),
                });
                true
            },
            None,
            None,
            None,
        )?;
        Ok(files)
    }

    pub fn get_commit_message(&self, commit: &Commit) -> String {
        commit.summary().unwrap_or("").to_string()
    }

    pub fn get_commit_author(&self, commit: &Commit) -> (String, String) {
        let author = commit.author();
        (
            author.name().unwrap_or("unknown").to_string(),
            author.email().unwrap_or("").to_string(),
        )
    }

    pub fn get_commit_time(&self, commit: &Commit) -> String {
        let time = commit.time();
        chrono::DateTime::from_timestamp(time.seconds(), 0)
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
            .unwrap_or_else(|| "unknown".to_string())
    }

    pub fn revparse(&self, revision: &str) -> Result<Commit, GitError> {
        let obj = self.repo.revparse_single(revision)?;
        self.repo.find_commit(obj.id())?;
        let commit = self.repo.find_commit(obj.id())?;
        Ok(commit)
    }
}

#[derive(Debug, Clone)]
pub struct DiffFile {
    pub path: String,
    pub old_id: String,
    pub new_id: String,
}