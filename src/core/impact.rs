use crate::core::entities::{Entity, EntityType, ImpactResult, Dependent, RelationType};
use std::collections::HashSet;

pub struct ImpactAnalyzer;

impl ImpactAnalyzer {
    pub fn analyze(changed_entity: &Entity, all_entities: &[Entity]) -> ImpactResult {
        let mut dependents = Vec::new();
        let mut seen = HashSet::new();

        for entity in all_entities {
            if entity.id == changed_entity.id {
                continue;
            }

            if let Some(relation) = Self::find_relation(changed_entity, entity) {
                if seen.insert(entity.id.clone()) {
                    dependents.push(Dependent {
                        entity: entity.clone(),
                        relation_type: relation,
                        file_path: entity.file_path.clone(),
                    });
                }
            }
        }

        let cross_file_count = dependents.iter().filter(|d| d.file_path != changed_entity.file_path).count();
        let risk_score = (dependents.len() * 10 + cross_file_count * 5) as u32;

        ImpactResult {
            entity: changed_entity.clone(),
            dependents,
            risk_score,
        }
    }

    fn find_relation(entity: &Entity, dependent: &Entity) -> Option<RelationType> {
        if entity.file_path == dependent.file_path {
            if dependent.entity_name.contains(entity.entity_name.as_str()) ||
               dependent.entity_type == EntityType::Method {
                Some(RelationType::Calls)
            } else {
                Some(RelationType::Uses)
            }
        } else {
            // Cross-file: treat same parent directory as same Rust module
            // (e.g. src/auth/login.rs and src/auth/session.rs both in src/auth/).
            // The previous stem-substring heuristic produced false negatives
            // for siblings with different stems (login vs session) and false
            // positives for unrelated files with overlapping stems.
            let entity_dir = std::path::Path::new(&entity.file_path)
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
    use crate::core::entities::{Entity, EntityType};

    fn make_entity(file_path: &str, name: &str, et: EntityType) -> Entity {
        Entity::new(et, name.to_string(), file_path.to_string(), 1, 10, None, "rust".to_string())
    }

    #[test]
    fn find_relation_unrelated_cross_file_returns_none() {
        // Regression: the cross-file else branch used to return
        // RelationType::Imports unconditionally, which made every
        // entity in the repo show up as an Imports dependent. Now
        // unrelated files must return None.
        let changed = make_entity("src/auth/login.rs", "validate", EntityType::Function);
        let dep = make_entity("src/utils/strings.rs", "trim", EntityType::Function);
        assert_eq!(ImpactAnalyzer::find_relation(&changed, &dep), None);
    }

    #[test]
    fn find_relation_same_module_returns_imports() {
        let changed = make_entity("src/auth/login.rs", "validate", EntityType::Function);
        let dep = make_entity("src/auth/session.rs", "load", EntityType::Function);
        assert_eq!(
            ImpactAnalyzer::find_relation(&changed, &dep),
            Some(RelationType::Imports)
        );
    }

    #[test]
    fn find_relation_same_file_calls_when_name_substring() {
        let changed = make_entity("src/app.rs", "main", EntityType::Function);
        let dep = make_entity("src/app.rs", "main_inner", EntityType::Function);
        assert_eq!(
            ImpactAnalyzer::find_relation(&changed, &dep),
            Some(RelationType::Calls)
        );
    }

    #[test]
    fn find_relation_same_file_uses_when_no_substring_match() {
        let changed = make_entity("src/app.rs", "main", EntityType::Function);
        let dep = make_entity("src/app.rs", "helper", EntityType::Function);
        assert_eq!(
            ImpactAnalyzer::find_relation(&changed, &dep),
            Some(RelationType::Uses)
        );
    }

    #[test]
    fn analyze_unrelated_entity_is_not_a_dependent() {
        // End-to-end: analyze must not surface the unrelated entity
        // as a dependent at all.
        let changed = make_entity("src/auth/login.rs", "validate", EntityType::Function);
        let unrelated = make_entity("src/utils/strings.rs", "trim", EntityType::Function);
        let result = ImpactAnalyzer::analyze(&changed, &[changed.clone(), unrelated]);
        assert!(result.dependents.is_empty(), "unrelated entity must not be a dependent");
    }
}