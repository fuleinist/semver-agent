use rusqlite::{Connection, Result, params};
use std::path::Path;
use crate::core::entities::{Entity, ImportEdge};
use thiserror::Error;

#[derive(Error, Debug)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Entity not found: {0}")]
    NotFound(String),
    #[error("Already initialized")]
    AlreadyInitialized,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn new(path: &Path) -> Result<Self, DbError> {
        let conn = Connection::open(path)?;
        Ok(Self { conn })
    }

    pub fn init_schema(&self) -> Result<(), DbError> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS entities (
                id TEXT PRIMARY KEY,
                commit_hash TEXT NOT NULL,
                entity_type TEXT NOT NULL,
                entity_name TEXT NOT NULL,
                file_path TEXT NOT NULL,
                start_line INTEGER NOT NULL,
                end_line INTEGER NOT NULL,
                signature TEXT,
                language TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_commit ON entities(commit_hash);
            CREATE INDEX IF NOT EXISTS idx_file ON entities(file_path);
            CREATE INDEX IF NOT EXISTS idx_name ON entities(entity_name);

            CREATE TABLE IF NOT EXISTS imports (
                id TEXT PRIMARY KEY,
                commit_hash TEXT NOT NULL,
                source_file TEXT NOT NULL,
                target TEXT NOT NULL,
                imported_names TEXT,
                language TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_imports_commit ON imports(commit_hash);
            CREATE INDEX IF NOT EXISTS idx_imports_source ON imports(source_file);
            CREATE INDEX IF NOT EXISTS idx_imports_target ON imports(target);

            CREATE TABLE IF NOT EXISTS repo_state (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            "
        )?;
        Ok(())
    }

    pub fn insert_entity(&self, entity: &Entity, commit_hash: &str) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO entities (id, commit_hash, entity_type, entity_name, file_path, start_line, end_line, signature, language)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                entity.id,
                commit_hash,
                entity.entity_type.to_string(),
                entity.entity_name,
                entity.file_path,
                entity.start_line,
                entity.end_line,
                entity.signature,
                entity.language,
            ],
        )?;
        Ok(())
    }

    pub fn get_entities_at_commit(&self, commit_hash: &str) -> Result<Vec<Entity>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, entity_type, entity_name, file_path, start_line, end_line, signature, language
             FROM entities WHERE commit_hash = ?1"
        )?;
        let entities = stmt.query_map(params![commit_hash], |row| {
            let et_str: String = row.get(1)?;
            Ok(Entity {
                id: row.get(0)?,
                entity_type: crate::core::entities::EntityType::from(et_str.as_str()),
                entity_name: row.get(2)?,
                file_path: row.get(3)?,
                start_line: row.get(4)?,
                end_line: row.get(5)?,
                signature: row.get(6)?,
                language: row.get(7)?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(entities)
    }

    pub fn get_entity_history(&self, file_path: &str, name: &str) -> Result<Vec<(String, String)>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT commit_hash, entity_name FROM entities
             WHERE file_path = ?1 AND entity_name = ?2
             ORDER BY commit_hash"
        )?;
        let rows = stmt.query_map(params![file_path, name], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn set_repo_state(&self, key: &str, value: &str) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO repo_state (key, value) VALUES (?1, ?2)",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_repo_state(&self, key: &str) -> Result<Option<String>, DbError> {
        let mut stmt = self.conn.prepare("SELECT value FROM repo_state WHERE key = ?1")?;
        let mut rows = stmt.query(params![key])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row.get(0)?))
        } else {
            Ok(None)
        }
    }

    pub fn insert_import(&self, edge: &ImportEdge, commit_hash: &str) -> Result<(), DbError> {
        self.conn.execute(
            "INSERT OR REPLACE INTO imports (id, commit_hash, source_file, target, imported_names, language)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                edge.id,
                commit_hash,
                edge.source_file,
                edge.target,
                edge.imported_names.join(","),
                edge.language,
            ],
        )?;
        Ok(())
    }

    pub fn get_imports_at_commit(&self, commit_hash: &str) -> Result<Vec<ImportEdge>, DbError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source_file, target, imported_names, language
             FROM imports WHERE commit_hash = ?1"
        )?;
        let edges = stmt.query_map(params![commit_hash], |row| {
            let names_str: String = row.get(3)?;
            let names: Vec<String> = if names_str.is_empty() {
                Vec::new()
            } else {
                names_str.split(',').map(|s| s.to_string()).collect()
            };
            Ok(ImportEdge {
                id: row.get(0)?,
                source_file: row.get(1)?,
                target: row.get(2)?,
                imported_names: names,
                language: row.get(4)?,
            })
        })?.collect::<Result<Vec<_>, _>>()?;
        Ok(edges)
    }

    pub fn clear_commit(&self, commit_hash: &str) -> Result<(), DbError> {
        self.conn.execute("DELETE FROM entities WHERE commit_hash = ?1", params![commit_hash])?;
        self.conn.execute("DELETE FROM imports WHERE commit_hash = ?1", params![commit_hash])?;
        Ok(())
    }

    pub fn count_entities(&self) -> Result<i64, DbError> {
        let count: i64 = self.conn.query_row("SELECT COUNT(*) FROM entities", [], |row| row.get(0))?;
        Ok(count)
    }

    pub fn count_commits(&self) -> Result<i64, DbError> {
        let count: i64 = self.conn.query_row("SELECT COUNT(DISTINCT commit_hash) FROM entities", [], |row| row.get(0))?;
        Ok(count)
    }
}