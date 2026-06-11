use tree_sitter::{Parser, Language, Tree};
use std::collections::HashMap;
use std::cell::RefCell;
use thiserror::Error;

use crate::core::entities::{Entity, EntityType};

#[derive(Error, Debug)]
pub enum ParseError {
    #[error("Tree-sitter error: {0}")]
    TreeSitter(String),
    #[error("Unsupported language: {0}")]
    UnsupportedLanguage(String),
}

pub struct ParserRegistry {
    parsers: HashMap<String, RefCell<Parser>>,
}

impl ParserRegistry {
    pub fn new() -> Self {
        let mut registry = Self {
            parsers: HashMap::new(),
        };
        registry.register_language("rust", tree_sitter_rust::LANGUAGE);
        registry.register_language("go", tree_sitter_go::LANGUAGE);
        registry.register_language("typescript", tree_sitter_typescript::LANGUAGE_TSX);
        registry.register_language("javascript", tree_sitter_javascript::LANGUAGE);
        registry.register_language("python", tree_sitter_python::LANGUAGE);
        registry
    }

    fn register_language(&mut self, name: &str, language_fn: tree_sitter_language::LanguageFn) {
        let language: Language = language_fn.into();
        let mut parser = Parser::new();
        parser.set_language(&language).unwrap();
        self.parsers.insert(name.to_string(), RefCell::new(parser));
    }

    pub fn parse_file(&self, source: &[u8], language: &str) -> Result<Tree, ParseError> {
        let parser_cell = self.parsers.get(language)
            .ok_or_else(|| ParseError::UnsupportedLanguage(language.to_string()))?;
        let mut parser = parser_cell.borrow_mut();
        parser.parse(source, None)
            .ok_or_else(|| ParseError::TreeSitter("Parse failed".to_string()))
    }

    pub fn extract_entities(&self, source: &str, file_path: &str, language: &str) -> Vec<Entity> {
        let source_bytes = source.as_bytes();
        let tree = match self.parse_file(source_bytes, language) {
            Ok(t) => t,
            Err(_) => return Vec::new(),
        };
        let root = tree.root_node();
        self.walk_node(root, source_bytes, file_path, language)
    }

    fn walk_node(&self, node: tree_sitter::Node, source: &[u8], file_path: &str, language: &str) -> Vec<Entity> {
        let mut entities = Vec::new();
        let node_kind = node.kind();

        let (entity_type, name_node) = match (language, node_kind) {
            ("rust", "function_item") => (Some(EntityType::Function), node.child_by_field_name("name")),
            ("rust", "struct_item") => (Some(EntityType::Struct), node.child_by_field_name("name")),
            ("rust", "enum_item") => (Some(EntityType::Enum), node.child_by_field_name("name")),
            ("rust", "impl_item") => (Some(EntityType::Struct), node.child_by_field_name("type")),

            ("go", "function_declaration") => (Some(EntityType::Function), node.child_by_field_name("name")),
            ("go", "type_declaration") => {
                let name_node = node.child_by_field_name("name");
                let type_spec = node.child_by_field_name("type");
                let et = if let Some(spec) = type_spec {
                    if spec.kind() == "struct_type" {
                        EntityType::Struct
                    } else if spec.kind() == "interface_type" {
                        EntityType::Interface
                    } else {
                        EntityType::Struct
                    }
                } else {
                    EntityType::Struct
                };
                (Some(et), name_node)
            }

            ("typescript" | "javascript", "function_declaration") => (Some(EntityType::Function), node.child_by_field_name("name")),
            ("typescript" | "javascript", "class_declaration") => (Some(EntityType::Class), node.child_by_field_name("name")),
            ("typescript" | "javascript", "interface_declaration") => (Some(EntityType::Interface), node.child_by_field_name("name")),
            ("typescript" | "javascript", "enum_declaration") => (Some(EntityType::Enum), node.child_by_field_name("name")),

            ("python", "function_definition") => (Some(EntityType::Function), node.child_by_field_name("name")),
            ("python", "class_definition") => (Some(EntityType::Class), node.child_by_field_name("name")),
            ("python", "decorated_definition") => {
                let inner = node.child_by_field_name("definition");
                if let Some(def) = inner {
                    if def.kind() == "function_definition" {
                        (Some(EntityType::Function), def.child_by_field_name("name"))
                    } else if def.kind() == "class_definition" {
                        (Some(EntityType::Class), def.child_by_field_name("name"))
                    } else {
                        (None, None)
                    }
                } else {
                    (None, None)
                }
            }

            _ => (None, None),
        };

        if let (Some(et), Some(name_node)) = (entity_type, name_node) {
            let name = name_node.utf8_text(source).unwrap_or("").to_string();
            let start_line = node.start_position().row + 1;
            let end_line = node.end_position().row + 1;
            let signature = Some(Self::extract_signature(node, source));

            entities.push(Entity::new(
                et,
                name,
                file_path.to_string(),
                start_line as u32,
                end_line as u32,
                signature,
                language.to_string(),
            ));
        }

        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                entities.extend(self.walk_node(child, source, file_path, language));
            }
        }

        entities
    }

    fn extract_signature(node: tree_sitter::Node, source: &[u8]) -> String {
        let start = node.start_byte();
        let end = node.end_byte();
        let text = &source[start..end];
        let end_idx = text.iter().position(|&b| b == b'\n').unwrap_or(text.len());
        String::from_utf8_lossy(&text[..end_idx]).to_string()
    }
}

impl Default for ParserRegistry {
    fn default() -> Self {
        Self::new()
    }
}

pub fn detect_language(file_path: &str) -> Option<&'static str> {
    let ext = std::path::Path::new(file_path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");

    match ext {
        "rs" => Some("rust"),
        "go" => Some("go"),
        "ts" | "tsx" => Some("typescript"),
        "js" | "jsx" => Some("javascript"),
        "py" => Some("python"),
        _ => None,
    }
}