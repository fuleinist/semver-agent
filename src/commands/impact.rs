use std::path::Path;
use crate::core::db::{Database, DbError};
use crate::core::impact::ImpactAnalyzer;
use thiserror::Error;
use serde_json::json;

#[derive(Error, Debug)]
pub enum ImpactError {
    #[error("Database error: {0}")]
    Db(#[from] DbError),
    #[error("Entity not found: {0}")]
    NotFound(String),
}

pub fn run(file: &str, name: &str) -> Result<String, ImpactError> {
    let db = Database::new(Path::new(".semver-agent.db"))?;

    let state = db.get_repo_state("last_commit")?
        .ok_or_else(|| ImpactError::NotFound("No indexed state found. Run `semver-agent scan` first.".to_string()))?;

    let normalized_file = file.replace('\\', "/");
    let entities = db.get_entities_at_commit(&state)?;
    let changed_entity = entities.iter()
        .find(|e| e.file_path == normalized_file && e.entity_name == name)
        .ok_or_else(|| ImpactError::NotFound(format!("{}:{} not found in index", file, name)))?
        .clone();

    let imports = db.get_imports_at_commit(&state)?;
    let import_graph = ImpactAnalyzer::build_import_graph(&imports);
    let result = ImpactAnalyzer::analyze_with_imports(&changed_entity, &entities, &import_graph);

    let dependents = result.dependents.iter().map(|d| {
        json!({
            "file": d.entity.file_path,
            "name": d.entity.entity_name,
            "type": d.entity.entity_type.to_string(),
            "relation": format!("{:?}", d.relation_type).to_lowercase(),
            "source": if d.file_path == result.entity.file_path { "same_file" } else { "import_graph" }
        })
    }).collect::<Vec<_>>();

    Ok(json!({
        "entity": {
            "file": result.entity.file_path,
            "name": result.entity.entity_name,
            "type": result.entity.entity_type.to_string(),
            "start_line": result.entity.start_line,
            "end_line": result.entity.end_line
        },
        "dependents": dependents,
        "dependents_count": dependents.len(),
        "risk_score": result.risk_score,
        "risk_level": if result.risk_score > 50 { "high" } else if result.risk_score > 20 { "medium" } else { "low" }
    }).to_string())
}