use crate::core::entities::{Entity, EntityType, ImpactResult, Dependent, RelationType, ImportEdge, ImportGraph};
use std::collections::{HashSet, HashMap};

pub struct ImpactAnalyzer;

impl ImpactAnalyzer {
    /// Build an import graph from a list of import edges.
    /// Maps each source file to the set of module paths it imports.
    pub fn build_import_graph(imports: &[ImportEdge]) -> ImportGraph {
        let mut graph: ImportGraph = HashMap::new();
        for edge in imports {
            graph.entry(edge.source_file.clone())
                .or_default()
                .push(edge.target.clone());
        }
        graph
    }

    /// Resolve a file path to its module path for import matching.
    /// E.g. `src/auth/login.rs` → `crate::auth::login` (Rust),
    /// or `src/auth/login.ts` → `./src/auth/login` (TS/JS).
    fn file_to_module_path(file_path: &str, language: &str) -> String {
        let path = std::path::Path::new(file_path);
        let stem = path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let parent = path.parent()
            .and_then(|p| p.to_str())
            .unwrap_or("");

        match language {
            "rust" => {
                // Rust module paths are relative to `src/`:
                // `src/main.rs` → `crate`
                // `src/lib.rs` → `crate`
                // `src/auth/login.rs` → `crate::auth::login`
                // `src/auth/mod.rs` → `crate::auth`
                let relative = path.strip_prefix("src")
                    .unwrap_or(path)
                    .with_extension("");
                let rel_str = relative.to_string_lossy().replace('\\', "/");
                // Split into components
                let parts: Vec<&str> = rel_str.split('/').filter(|s| !s.is_empty()).collect();
                if parts.is_empty() || parts == ["main"] || parts == ["lib"] {
                    "crate".to_string()
                } else if parts.last() == Some(&"mod") || parts.last() == Some(&"lib") {
                    // `auth/mod.rs` → `crate::auth`
                    format!("crate::{}", parts[..parts.len()-1].join("::"))
                } else {
                    format!("crate::{}", parts.join("::"))
                }
            }
            "go" => {
                // Go packages are directories; file name doesn't matter
                parent.replace('/', "/")
            }
            "typescript" | "javascript" => {
                // TS/JS: relative imports use `./` prefix
                let rel = if parent.is_empty() || parent == "." {
                    format!("./{}", stem)
                } else {
                    format!("./{}/{}", parent.replace('\\', "/"), stem)
                };
                rel
            }
            "python" => {
                // Python: `src/auth/login.py` → `src.auth.login`
                let without_ext = path.with_extension("");
                let py_path = without_ext.to_string_lossy().replace('\\', "/");
                // Strip leading `./` if present
                py_path.trim_start_matches("./").replace('/', ".")
            }
            _ => file_path.to_string(),
        }
    }

    /// Check if a file's module path matches an import target.
    /// Handles Rust `crate::` prefix, Go package paths, TS relative imports, Python dotted paths.
    fn module_matches_import(file_module: &str, import_target: &str, language: &str) -> bool {
        match language {
            "rust" => {
                // Import targets: `crate::auth::login`, `super::auth`, `std::collections`
                // File module: `crate::auth::login`
                // Match: exact, or import target is a prefix of file module
                file_module == import_target
                    || file_module.starts_with(&format!("{}::", import_target))
                    || import_target == file_module
                    || import_target.starts_with(&format!("{}::", file_module))
            }
            "go" => {
                // Go imports are full package paths like `fmt`, `os`, `github.com/foo/bar`
                // File module is the directory path. Match suffix.
                file_module.ends_with(import_target) || import_target.ends_with(file_module)
            }
            "typescript" | "javascript" => {
                // TS relative imports: `./auth/login` or `../utils/helper`
                // File module: `./auth/login`
                // Match: exact or one is prefix of the other
                let normalized_target = import_target
                    .trim_start_matches("./")
                    .trim_start_matches("../")
                    .trim_end_matches("/index");
                let normalized_file = file_module.trim_start_matches("./");
                normalized_file == normalized_target
                    || normalized_file.starts_with(&format!("{}/", normalized_target))
                    || normalized_target.starts_with(&format!("{}/", normalized_file))
            }
            "python" => {
                // Python dotted paths: `os.path`, `src.auth.login`
                file_module == import_target
                    || file_module.starts_with(&format!("{}.", import_target))
                    || import_target.starts_with(&format!("{}.", file_module))
            }
            _ => file_module == import_target,
        }
    }

    /// Find all files that import a given file, using the import graph.
    fn find_importers(file_path: &str, language: &str, import_graph: &ImportGraph) -> Vec<String> {
        let file_module = Self::file_to_module_path(file_path, language);
        let mut importers = Vec::new();

        for (source_file, targets) in import_graph {
            for target in targets {
                if Self::module_matches_import(&file_module, target, language) {
                    importers.push(source_file.clone());
                    break;
                }
            }
        }

        importers
    }

    /// Given a changed entity and all entities + import graph, find dependents.
    pub fn analyze_with_imports(
        changed_entity: &Entity,
        all_entities: &[Entity],
        import_graph: &ImportGraph,
    ) -> ImpactResult {
        let mut dependents = Vec::new();
        let mut seen = HashSet::new();

        // Find which files import the changed entity's file
        let importers = Self::find_importers(
            &changed_entity.file_path,
            &changed_entity.language,
            import_graph,
        );

        for entity in all_entities {
            if entity.id == changed_entity.id {
                continue;
            }

            if let Some(relation) = Self::find_relation(changed_entity, entity, &importers) {
                if seen.insert(entity.id.clone()) {
                    dependents.push(Dependent {
                        entity: entity.clone(),
                        relation_type: relation,
                        file_path: entity.file_path.clone(),
                    });
                }
            }
        }

        let cross_file_count = dependents.iter()
            .filter(|d| d.file_path != changed_entity.file_path)
            .count();
        let risk_score = (dependents.len() * 10 + cross_file_count * 5) as u32;

        ImpactResult {
            entity: changed_entity.clone(),
            dependents,
            risk_score,
        }
    }

    /// Legacy heuristic-based analysis (kept for backward compatibility).
    pub fn analyze(changed_entity: &Entity, all_entities: &[Entity]) -> ImpactResult {
        let mut dependents = Vec::new();
        let mut seen = HashSet::new();

        for entity in all_entities {
            if entity.id == changed_entity.id {
                continue;
            }

            if let Some(relation) = Self::find_relation_heuristic(changed_entity, entity) {
                if seen.insert(entity.id.clone()) {
                    dependents.push(Dependent {
                        entity: entity.clone(),
                        relation_type: relation,
                        file_path: entity.file_path.clone(),
                    });
                }
            }
        }

        let cross_file_count = dependents.iter()
            .filter(|d| d.file_path != changed_entity.file_path)
            .count();
        let risk_score = (dependents.len() * 10 + cross_file_count * 5) as u32;

        ImpactResult {
            entity: changed_entity.clone(),
            dependents,
            risk_score,
        }
    }

    /// New relation finder that uses actual import graph data.
    fn find_relation(
        changed: &Entity,
        dependent: &Entity,
        importers: &[String],
    ) -> Option<RelationType> {
        if changed.file_path == dependent.file_path {
            // Same file: use entity-name heuristics
            if dependent.entity_name.contains(changed.entity_name.as_str())
                || dependent.entity_type == EntityType::Method
            {
                Some(RelationType::Calls)
            } else {
                Some(RelationType::Uses)
            }
        } else if importers.contains(&dependent.file_path) {
            // The dependent's file imports the changed entity's file
            Some(RelationType::Imports)
        } else {
            None
        }
    }

    /// Legacy heuristic for backward compatibility.
    fn find_relation_heuristic(changed: &Entity, dependent: &Entity) -> Option<RelationType> {
        if changed.file_path == dependent.file_path {
            if dependent.entity_name.contains(changed.entity_name.as_str())
                || dependent.entity_type == EntityType::Method
            {
                Some(RelationType::Calls)
            } else {
                Some(RelationType::Uses)
            }
        } else {
            let entity_dir = std::path::Path::new(&changed.file_path)
                .parent()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let dep_dir = std::path::Path::new(&dependent.file_path)
                .parent()
                .and_then(|s| s.to_str())
                .unwrap_or("");

            if entity_dir == dep_dir && !entity_dir.is_empty() {
                Some(RelationType::Imports)
            } else {
                None
            }
        }
    }

    pub fn find_test_impact(changed_entities: &[Entity], all_entities: &[Entity]) -> Vec<Entity> {
        let mut test_files = Vec::new();

        for entity in all_entities {
            let file_name = std::path::Path::new(&entity.file_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("");

            if file_name.starts_with("test_") || file_name.ends_with("_test.rs") ||
               file_name.ends_with("_test.go") || file_name.contains("test.") {
                for changed in changed_entities {
                    let changed_mod = std::path::Path::new(&changed.file_path)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");
                    let test_mod = std::path::Path::new(&entity.file_path)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("");

                    if changed_mod == test_mod || test_mod.contains(changed_mod) {
                        test_files.push(entity.clone());
                        break;
                    }
                }
            }
        }

        test_files
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::entities::{Entity, EntityType, ImportEdge};

    fn make_entity(file_path: &str, name: &str, et: EntityType) -> Entity {
        Entity::new(et, name.to_string(), file_path.to_string(), 1, 10, None, "rust".to_string())
    }

    fn make_import(source: &str, target: &str) -> ImportEdge {
        ImportEdge::new(
            source.to_string(),
            target.to_string(),
            vec![],
            "rust".to_string(),
        )
    }

    #[test]
    fn find_relation_unrelated_cross_file_returns_none() {
        let changed = make_entity("src/auth/login.rs", "validate", EntityType::Function);
        let dep = make_entity("src/utils/strings.rs", "trim", EntityType::Function);
        let importers = vec![]; // no one imports src/utils/strings.rs
        assert_eq!(ImpactAnalyzer::find_relation(&changed, &dep, &importers), None);
    }

    #[test]
    fn find_relation_importer_detected() {
        let changed = make_entity("src/auth/login.rs", "validate", EntityType::Function);
        let dep = make_entity("src/utils/strings.rs", "trim", EntityType::Function);
        let importers = vec!["src/utils/strings.rs".to_string()];
        assert_eq!(
            ImpactAnalyzer::find_relation(&changed, &dep, &importers),
            Some(RelationType::Imports)
        );
    }

    #[test]
    fn find_relation_same_file_calls_when_name_substring() {
        let changed = make_entity("src/app.rs", "main", EntityType::Function);
        let dep = make_entity("src/app.rs", "main_inner", EntityType::Function);
        let importers = vec![];
        assert_eq!(
            ImpactAnalyzer::find_relation(&changed, &dep, &importers),
            Some(RelationType::Calls)
        );
    }

    #[test]
    fn find_relation_same_file_uses_when_no_substring_match() {
        let changed = make_entity("src/app.rs", "main", EntityType::Function);
        let dep = make_entity("src/app.rs", "helper", EntityType::Function);
        let importers = vec![];
        assert_eq!(
            ImpactAnalyzer::find_relation(&changed, &dep, &importers),
            Some(RelationType::Uses)
        );
    }

    #[test]
    fn analyze_unrelated_entity_is_not_a_dependent() {
        let changed = make_entity("src/auth/login.rs", "validate", EntityType::Function);
        let unrelated = make_entity("src/utils/strings.rs", "trim", EntityType::Function);
        let import_graph = ImpactAnalyzer::build_import_graph(&[]);
        let result = ImpactAnalyzer::analyze_with_imports(
            &changed,
            &[changed.clone(), unrelated],
            &import_graph,
        );
        assert!(result.dependents.is_empty(), "unrelated entity must not be a dependent");
    }

    #[test]
    fn analyze_importer_is_dependent() {
        let changed = make_entity("src/auth/login.rs", "validate", EntityType::Function);
        let dependent = make_entity("src/handlers/user.rs", "handle_user", EntityType::Function);
        let imports = vec![
            make_import("src/handlers/user.rs", "crate::auth::login"),
        ];
        let import_graph = ImpactAnalyzer::build_import_graph(&imports);
        let result = ImpactAnalyzer::analyze_with_imports(
            &changed,
            &[changed.clone(), dependent.clone()],
            &import_graph,
        );
        assert_eq!(result.dependents.len(), 1);
        assert_eq!(result.dependents[0].entity.entity_name, "handle_user");
        assert_eq!(result.dependents[0].relation_type, RelationType::Imports);
    }

    #[test]
    fn build_import_graph_groups_by_source() {
        let imports = vec![
            make_import("src/a.rs", "crate::b"),
            make_import("src/a.rs", "crate::c"),
            make_import("src/d.rs", "crate::e"),
        ];
        let graph = ImpactAnalyzer::build_import_graph(&imports);
        assert_eq!(graph.get("src/a.rs").unwrap().len(), 2);
        assert_eq!(graph.get("src/d.rs").unwrap().len(), 1);
        assert!(graph.get("src/b.rs").is_none());
    }

    #[test]
    fn file_to_module_path_rust() {
        assert_eq!(
            ImpactAnalyzer::file_to_module_path("src/main.rs", "rust"),
            "crate"
        );
        assert_eq!(
            ImpactAnalyzer::file_to_module_path("src/auth/login.rs", "rust"),
            "crate::auth::login"
        );
        assert_eq!(
            ImpactAnalyzer::file_to_module_path("src/auth/mod.rs", "rust"),
            "crate::auth"
        );
    }

    #[test]
    fn module_matches_import_rust() {
        assert!(ImpactAnalyzer::module_matches_import(
            "crate::auth::login",
            "crate::auth::login",
            "rust"
        ));
        assert!(ImpactAnalyzer::module_matches_import(
            "crate::auth::login",
            "crate::auth",
            "rust"
        ));
        assert!(!ImpactAnalyzer::module_matches_import(
            "crate::auth::login",
            "crate::utils",
            "rust"
        ));
    }

    #[test]
    fn find_importers_works() {
        let imports = vec![
            make_import("src/handlers/user.rs", "crate::auth::login"),
            make_import("src/handlers/user.rs", "crate::models"),
        ];
        let graph = ImpactAnalyzer::build_import_graph(&imports);
        let importers = ImpactAnalyzer::find_importers("src/auth/login.rs", "rust", &graph);
        assert_eq!(importers, vec!["src/handlers/user.rs"]);
    }

    #[test]
    fn analyze_with_imports_cascade_risk() {
        let changed = make_entity("src/core/db.rs", "query", EntityType::Function);
        let dep1 = make_entity("src/handlers/user.rs", "get_user", EntityType::Function);
        let dep2 = make_entity("src/handlers/post.rs", "get_post", EntityType::Function);
        let imports = vec![
            make_import("src/handlers/user.rs", "crate::core::db"),
            make_import("src/handlers/post.rs", "crate::core::db"),
        ];
        let graph = ImpactAnalyzer::build_import_graph(&imports);
        let result = ImpactAnalyzer::analyze_with_imports(
            &changed,
            &[changed.clone(), dep1, dep2],
            &graph,
        );
        assert_eq!(result.dependents.len(), 2);
        assert!(result.risk_score > 0);
    }
}
