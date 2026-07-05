use serde::{Deserialize, Serialize};
use std::fmt;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum EntityType {
    Function,
    Struct,
    Enum,
    Interface,
    Class,
    Method,
    Module,
    Variable,
}

impl fmt::Display for EntityType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EntityType::Function => write!(f, "function"),
            EntityType::Struct => write!(f, "struct"),
            EntityType::Enum => write!(f, "enum"),
            EntityType::Interface => write!(f, "interface"),
            EntityType::Class => write!(f, "class"),
            EntityType::Method => write!(f, "method"),
            EntityType::Module => write!(f, "module"),
            EntityType::Variable => write!(f, "variable"),
        }
    }
}

impl From<&str> for EntityType {
    fn from(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "function" => EntityType::Function,
            "struct" => EntityType::Struct,
            "enum" => EntityType::Enum,
            "interface" => EntityType::Interface,
            "class" => EntityType::Class,
            "method" => EntityType::Method,
            "module" => EntityType::Module,
            _ => EntityType::Variable,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entity {
    pub id: String,
    pub entity_type: EntityType,
    pub entity_name: String,
    pub file_path: String,
    pub start_line: u32,
    pub end_line: u32,
    pub signature: Option<String>,
    pub language: String,
}

impl Entity {
    pub fn new(
        entity_type: EntityType,
        entity_name: String,
        file_path: String,
        start_line: u32,
        end_line: u32,
        signature: Option<String>,
        language: String,
    ) -> Self {
        let id = Self::compute_id(&file_path, &entity_name, start_line);
        Self {
            id,
            entity_type,
            entity_name,
            file_path,
            start_line,
            end_line,
            signature,
            language,
        }
    }

    fn compute_id(file_path: &str, name: &str, start_line: u32) -> String {
        use sha2::{Sha256, Digest};
        let input = format!("{}:{}:{}", file_path, name, start_line);
        let hash = Sha256::digest(input.as_bytes());
        format!("{:x}", hash)[..16].to_string()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntityChange {
    pub entity: Entity,
    pub change_type: ChangeType,
    pub commit_hash: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ChangeType {
    Added,
    Removed,
    Modified,
}

impl fmt::Display for ChangeType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ChangeType::Added => write!(f, "added"),
            ChangeType::Removed => write!(f, "removed"),
            ChangeType::Modified => write!(f, "modified"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlameEntry {
    pub commit_hash: String,
    pub author: String,
    pub email: String,
    pub date: String,
    pub summary: String,
    pub entity: Entity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImpactResult {
    pub entity: Entity,
    pub dependents: Vec<Dependent>,
    pub risk_score: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dependent {
    pub entity: Entity,
    pub relation_type: RelationType,
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum RelationType {
    Imports,
    Uses,
    Extends,
    Implements,
    Calls,
}

/// A directed import edge: `source_file` imports `target` (a module path).
/// `imported_names` lists the specific names brought into scope (empty = glob/wildcard).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportEdge {
    pub id: String,
    pub source_file: String,
    pub target: String,
    pub imported_names: Vec<String>,
    pub language: String,
}

impl ImportEdge {
    pub fn new(
        source_file: String,
        target: String,
        imported_names: Vec<String>,
        language: String,
    ) -> Self {
        use sha2::{Sha256, Digest};
        let input = format!("{}:{}:{}", source_file, target, imported_names.join(","));
        let hash = Sha256::digest(input.as_bytes());
        let id = format!("{:x}", hash)[..16].to_string();
        Self { id, source_file, target, imported_names, language }
    }
}

/// Maps a source file to the set of module paths it imports.
pub type ImportGraph = HashMap<String, Vec<String>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_type_from_str_is_case_insensitive() {
        assert_eq!(EntityType::from("function"), EntityType::Function);
        assert_eq!(EntityType::from("FUNCTION"), EntityType::Function);
        assert_eq!(EntityType::from("Struct"), EntityType::Struct);
        assert_eq!(EntityType::from("interface"), EntityType::Interface);
        assert_eq!(EntityType::from("class"), EntityType::Class);
        assert_eq!(EntityType::from("method"), EntityType::Method);
    }

    #[test]
    fn entity_type_from_str_unknown_falls_back_to_variable() {
        assert_eq!(EntityType::from("widget"), EntityType::Variable);
        assert_eq!(EntityType::from(""), EntityType::Variable);
    }

    #[test]
    fn entity_type_display_round_trips() {
        for v in [
            EntityType::Function,
            EntityType::Struct,
            EntityType::Enum,
            EntityType::Interface,
            EntityType::Class,
            EntityType::Method,
            EntityType::Module,
            EntityType::Variable,
        ] {
            assert_eq!(EntityType::from(v.to_string().as_str()), v);
        }
    }

    #[test]
    fn change_type_display_uses_expected_words() {
        assert_eq!(ChangeType::Added.to_string(), "added");
        assert_eq!(ChangeType::Removed.to_string(), "removed");
        assert_eq!(ChangeType::Modified.to_string(), "modified");
    }

    #[test]
    fn entity_compute_id_is_deterministic() {
        let a = Entity::new(
            EntityType::Function,
            "foo".into(),
            "src/lib.rs".into(),
            10,
            20,
            Some("fn foo()".into()),
            "rust".into(),
        );
        let b = Entity::new(
            EntityType::Function,
            "foo".into(),
            "src/lib.rs".into(),
            10,
            20,
            Some("fn foo()".into()),
            "rust".into(),
        );
        assert_eq!(a.id, b.id);
        assert_eq!(a.id.len(), 16);
    }

    #[test]
    fn entity_compute_id_differs_on_start_line() {
        let a = Entity::new(
            EntityType::Function,
            "foo".into(),
            "src/lib.rs".into(),
            10,
            20,
            None,
            "rust".into(),
        );
        let b = Entity::new(
            EntityType::Function,
            "foo".into(),
            "src/lib.rs".into(),
            11,
            20,
            None,
            "rust".into(),
        );
        assert_ne!(a.id, b.id);
    }

    #[test]
    fn import_edge_compute_id_is_deterministic() {
        let a = ImportEdge::new(
            "src/a.rs".into(),
            "crate::b".into(),
            vec!["B".into()],
            "rust".into(),
        );
        let b = ImportEdge::new(
            "src/a.rs".into(),
            "crate::b".into(),
            vec!["B".into()],
            "rust".into(),
        );
        assert_eq!(a.id, b.id);
        assert_eq!(a.id.len(), 16);
    }
}