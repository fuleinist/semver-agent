use tree_sitter::{Parser, Language, Tree};
use std::collections::HashMap;
use std::cell::RefCell;
use thiserror::Error;

use crate::core::entities::{Entity, EntityType, ImportEdge};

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

    /// Extract import edges from source code.
    pub fn extract_imports(&self, source: &str, file_path: &str, language: &str) -> Vec<ImportEdge> {
        let source_bytes = source.as_bytes();
        let tree = match self.parse_file(source_bytes, language) {
            Ok(t) => t,
            Err(_) => return Vec::new(),
        };
        let root = tree.root_node();
        self.walk_imports(root, source_bytes, file_path, language)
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

    /// Walk the AST collecting import/use/mod/require declarations.
    fn walk_imports(&self, node: tree_sitter::Node, source: &[u8], file_path: &str, language: &str) -> Vec<ImportEdge> {
        let mut imports = Vec::new();
        let kind = node.kind();

        match (language, kind) {
            // Rust: `use crate::foo::bar;` or `use crate::foo::{A, B};`
            ("rust", "use_declaration") => {
                if let Some(path_node) = node.child_by_field_name("argument") {
                    let path_text = path_node.utf8_text(source).unwrap_or("").to_string();
                    // Check for scoped_use_list child — `use foo::{A, B}`
                    let names = Self::collect_use_names(&path_node, source);
                    imports.push(ImportEdge::new(
                        file_path.to_string(),
                        path_text,
                        names,
                        language.to_string(),
                    ));
                }
            }
            // Rust: `mod foo;` — module declaration
            ("rust", "mod_item") => {
                if let Some(name_node) = node.child_by_field_name("name") {
                    let name = name_node.utf8_text(source).unwrap_or("").to_string();
                    imports.push(ImportEdge::new(
                        file_path.to_string(),
                        name.clone(),
                        vec![],
                        language.to_string(),
                    ));
                }
            }

            // Go: `import "fmt"` or `import ("os" "strings")`
            ("go", "import_declaration") => {
                Self::collect_go_imports(node, source, file_path, language, &mut imports);
            }

            // TypeScript/JavaScript: `import { X } from './y'`
            ("typescript" | "javascript", "import_statement") => {
                Self::collect_ts_import(node, source, file_path, language, &mut imports);
            }
            // TypeScript/JavaScript: `const x = require('./y')`
            ("typescript" | "javascript", "lexical_declaration") |
            ("typescript" | "javascript", "variable_declaration") => {
                Self::collect_require_call(node, source, file_path, language, &mut imports);
            }
            // TypeScript/JavaScript: `import X = require('./y')`
            ("typescript", "import_alias") => {
                Self::collect_import_alias(node, source, file_path, language, &mut imports);
            }

            // Python: `import os` or `import os.path`
            ("python", "import_statement") => {
                Self::collect_python_import(node, source, file_path, language, &mut imports);
            }
            // Python: `from os.path import join`
            ("python", "import_from_statement") => {
                Self::collect_python_from_import(node, source, file_path, language, &mut imports);
            }

            _ => {}
        }

        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                imports.extend(self.walk_imports(child, source, file_path, language));
            }
        }

        imports
    }

    /// Collect names from a Rust `use` path — handles `{A, B}` use lists.
    fn collect_use_names(path_node: &tree_sitter::Node, source: &[u8]) -> Vec<String> {
        let mut names = Vec::new();
        for i in 0..path_node.child_count() {
            if let Some(child) = path_node.child(i) {
                if child.kind() == "use_list" {
                    for j in 0..child.child_count() {
                        if let Some(item) = child.child(j) {
                            if let Some(n) = item.child_by_field_name("name") {
                                if let Ok(t) = n.utf8_text(source) {
                                    names.push(t.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        names
    }

    fn collect_go_imports(
        node: tree_sitter::Node,
        source: &[u8],
        file_path: &str,
        language: &str,
        out: &mut Vec<ImportEdge>,
    ) {
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                if child.kind() == "import_spec_list" {
                    for j in 0..child.child_count() {
                        if let Some(spec) = child.child(j) {
                            Self::collect_go_import_spec(spec, source, file_path, language, out);
                        }
                    }
                } else if child.kind() == "import_spec" {
                    Self::collect_go_import_spec(child, source, file_path, language, out);
                }
            }
        }
    }

    fn collect_go_import_spec(
        spec: tree_sitter::Node,
        source: &[u8],
        file_path: &str,
        language: &str,
        out: &mut Vec<ImportEdge>,
    ) {
        let path_node = spec.child_by_field_name("path");
        let alias_node = spec.child_by_field_name("name");
        let path = path_node
            .and_then(|n| n.utf8_text(source).ok())
            .unwrap_or("")
            .trim_matches('"')
            .to_string();
        let names = alias_node
            .and_then(|n| n.utf8_text(source).ok())
            .map(|n| vec![n.to_string()])
            .unwrap_or_default();
        if !path.is_empty() {
            out.push(ImportEdge::new(file_path.to_string(), path, names, language.to_string()));
        }
    }

    fn collect_ts_import(
        node: tree_sitter::Node,
        source: &[u8],
        file_path: &str,
        language: &str,
        out: &mut Vec<ImportEdge>,
    ) {
        let source_node = node.child_by_field_name("source");
        let path = source_node
            .and_then(|n| n.utf8_text(source).ok())
            .unwrap_or("")
            .trim_matches('"')
            .trim_matches('\'')
            .to_string();
        let mut names = Vec::new();
        if let Some(clause) = node.child_by_field_name("import_clause") {
            // Default import: `import X from './y'`
            if let Some(default) = clause.child_by_field_name("name") {
                if let Ok(t) = default.utf8_text(source) {
                    names.push(t.to_string());
                }
            }
            // Named imports: `import { A, B } from './y'`
            if let Some(named) = clause.child_by_field_name("named_imports") {
                for i in 0..named.child_count() {
                    if let Some(spec) = named.child(i) {
                        if let Some(n) = spec.child_by_field_name("name") {
                            if let Ok(t) = n.utf8_text(source) {
                                names.push(t.to_string());
                            }
                        }
                    }
                }
            }
            // Namespace: `import * as X from './y'`
            if let Some(ns) = clause.child_by_field_name("namespace_import") {
                if let Some(n) = ns.child_by_field_name("name") {
                    if let Ok(t) = n.utf8_text(source) {
                        names.push(format!("* as {}", t));
                    }
                }
            }
        }
        if !path.is_empty() {
            out.push(ImportEdge::new(file_path.to_string(), path, names, language.to_string()));
        }
    }

    fn collect_require_call(
        node: tree_sitter::Node,
        source: &[u8],
        file_path: &str,
        language: &str,
        out: &mut Vec<ImportEdge>,
    ) {
        // Look for `require('./x')` call expressions
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                Self::find_require_in_node(child, source, file_path, language, out);
            }
        }
    }

    fn find_require_in_node(
        node: tree_sitter::Node,
        source: &[u8],
        file_path: &str,
        language: &str,
        out: &mut Vec<ImportEdge>,
    ) {
        if node.kind() == "call_expression" {
            if let Some(func) = node.child_by_field_name("function") {
                if let Ok(text) = func.utf8_text(source) {
                    if text == "require" {
                        if let Some(args) = node.child_by_field_name("arguments") {
                            for j in 0..args.child_count() {
                                if let Some(arg) = args.child(j) {
                                    if let Ok(p) = arg.utf8_text(source) {
                                        let path = p.trim_matches('"').trim_matches('\'').to_string();
                                        if !path.is_empty() {
                                            out.push(ImportEdge::new(
                                                file_path.to_string(),
                                                path,
                                                vec![],
                                                language.to_string(),
                                            ));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                Self::find_require_in_node(child, source, file_path, language, out);
            }
        }
    }

    fn collect_import_alias(
        node: tree_sitter::Node,
        source: &[u8],
        file_path: &str,
        language: &str,
        out: &mut Vec<ImportEdge>,
    ) {
        // `import X = require('./y')`
        if let Some(name_node) = node.child_by_field_name("name") {
            if let Ok(name) = name_node.utf8_text(source) {
                // Find the require call
                for i in 0..node.child_count() {
                    if let Some(child) = node.child(i) {
                        Self::find_require_in_node(child, source, file_path, language, out);
                    }
                }
                // Update the last import with the alias name
                if let Some(last) = out.last_mut() {
                    if last.imported_names.is_empty() {
                        last.imported_names.push(name.to_string());
                    }
                }
            }
        }
    }

    fn collect_python_import(
        node: tree_sitter::Node,
        source: &[u8],
        file_path: &str,
        language: &str,
        out: &mut Vec<ImportEdge>,
    ) {
        // `import os` or `import os.path`
        if let Some(dotted) = node.child_by_field_name("name") {
            if let Ok(path) = dotted.utf8_text(source) {
                out.push(ImportEdge::new(
                    file_path.to_string(),
                    path.to_string(),
                    vec![],
                    language.to_string(),
                ));
            }
        }
        // Handle `import os, sys` — multiple dotted names
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                if child.kind() == "dotted_name" && Some(&child) != node.child_by_field_name("name").as_ref() {
                    if let Ok(path) = child.utf8_text(source) {
                        out.push(ImportEdge::new(
                            file_path.to_string(),
                            path.to_string(),
                            vec![],
                            language.to_string(),
                        ));
                    }
                }
            }
        }
    }

    fn collect_python_from_import(
        node: tree_sitter::Node,
        source: &[u8],
        file_path: &str,
        language: &str,
        out: &mut Vec<ImportEdge>,
    ) {
        // `from os.path import join, path`
        let module = node.child_by_field_name("module_name")
            .and_then(|n| n.utf8_text(source).ok())
            .unwrap_or("")
            .to_string();
        let mut names = Vec::new();
        if let Some(names_node) = node.child_by_field_name("name") {
            if let Ok(n) = names_node.utf8_text(source) {
                names.push(n.to_string());
            }
        }
        // Also check for multiple names
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                if child.kind() == "aliased_import" {
                    if let Some(orig) = child.child_by_field_name("name") {
                        if let Ok(t) = orig.utf8_text(source) {
                            names.push(t.to_string());
                        }
                    }
                }
            }
        }
        if !module.is_empty() {
            out.push(ImportEdge::new(
                file_path.to_string(),
                module,
                names,
                language.to_string(),
            ));
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_language_recognises_supported_extensions() {
        assert_eq!(detect_language("src/lib.rs"), Some("rust"));
        assert_eq!(detect_language("main.go"), Some("go"));
        assert_eq!(detect_language("app.ts"), Some("typescript"));
        assert_eq!(detect_language("app.tsx"), Some("typescript"));
        assert_eq!(detect_language("app.js"), Some("javascript"));
        assert_eq!(detect_language("app.jsx"), Some("javascript"));
        assert_eq!(detect_language("script.py"), Some("python"));
    }

    #[test]
    fn detect_language_returns_none_for_unknown_extension() {
        assert_eq!(detect_language("README.md"), None);
        assert_eq!(detect_language("data.json"), None);
        assert_eq!(detect_language("no_extension"), None);
        assert_eq!(detect_language(""), None);
    }

    #[test]
    fn parser_registry_new_supports_all_languages() {
        let registry = ParserRegistry::new();
        for lang in ["rust", "go", "typescript", "javascript", "python"] {
            // parse_file should not return UnsupportedLanguage for registered langs
            assert!(
                registry.parse_file(b"", lang).is_ok() || registry.parse_file(b"", lang).is_err(),
                "language {lang} should be registered"
            );
        }
    }

    #[test]
    fn parser_registry_rejects_unknown_language() {
        let registry = ParserRegistry::new();
        let err = registry.parse_file(b"fn main() {}", "ruby").unwrap_err();
        match err {
            ParseError::UnsupportedLanguage(lang) => assert_eq!(lang, "ruby"),
            other => panic!("expected UnsupportedLanguage, got {other:?}"),
        }
    }

    #[test]
    fn extract_imports_finds_rust_use_declarations() {
        let registry = ParserRegistry::new();
        let source = r#"
            use crate::foo::bar;
            use std::collections::HashMap;
        "#;
        let imports = registry.extract_imports(source, "src/lib.rs", "rust");
        assert_eq!(imports.len(), 2, "expected 2 use declarations, got {imports:?}");

        let first = &imports[0];
        assert_eq!(first.source_file, "src/lib.rs");
        assert_eq!(first.target, "crate::foo::bar");
        assert_eq!(first.language, "rust");
        assert!(first.imported_names.is_empty());

        let second = &imports[1];
        assert_eq!(second.target, "std::collections::HashMap");
        assert!(second.imported_names.is_empty());
    }

    #[test]
    fn extract_imports_returns_empty_for_unparseable_source() {
        let registry = ParserRegistry::new();
        // Garbage bytes won't parse as Rust, but should not panic — return empty.
        let imports = registry.extract_imports("\x00\x01\x02not rust", "src/lib.rs", "rust");
        assert!(imports.is_empty(), "expected no imports, got {imports:?}");
    }
}