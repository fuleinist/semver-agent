use crate::core::entities::{Entity, EntityChange, ChangeType};

pub struct Differ;

impl Differ {
    pub fn diff_entities(old: &[Entity], new: &[Entity]) -> Vec<EntityChange> {
        let mut changes = Vec::new();

        let old_map: std::collections::HashMap<&str, &Entity> = old.iter()
            .map(|e| (e.id.as_str(), e))
            .collect();
        let new_map: std::collections::HashMap<&str, &Entity> = new.iter()
            .map(|e| (e.id.as_str(), e))
            .collect();

        for entity in old {
            if !new_map.contains_key(entity.id.as_str()) {
                changes.push(EntityChange {
                    entity: entity.clone(),
                    change_type: ChangeType::Removed,
                    commit_hash: String::new(),
                });
            }
        }

        for entity in new {
            if let Some(old_entity) = old_map.get(entity.id.as_str()) {
                if old_entity.entity_name != entity.entity_name ||
                   old_entity.start_line != entity.start_line ||
                   old_entity.end_line != entity.end_line {
                    changes.push(EntityChange {
                        entity: entity.clone(),
                        change_type: ChangeType::Modified,
                        commit_hash: String::new(),
                    });
                }
            } else {
                changes.push(EntityChange {
                    entity: entity.clone(),
                    change_type: ChangeType::Added,
                    commit_hash: String::new(),
                });
            }
        }

        changes
    }
}