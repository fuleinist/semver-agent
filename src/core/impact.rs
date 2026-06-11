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
            let entity_mod = std::path::Path::new(&entity.file_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");
            let dep_file = std::path::Path::new(&dependent.file_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("");

            if entity_mod == dep_file || entity_mod.to_lowercase().contains(&dep_file.to_lowercase()) {
                Some(RelationType::Imports)
            } else {
                Some(RelationType::Imports)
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