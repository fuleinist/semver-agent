use std::path::Path;
use walkdir::WalkDir;
use thiserror::Error;
use crate::core::parser::{ParserRegistry, detect_language};
use crate::core::entities::{Entity, ImportEdge};

#[derive(Error, Debug)]
pub enum ScanError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Parse error: {0}")]
    Parse(String),
}

pub struct Scanner {
    parser_registry: ParserRegistry,
}

impl Scanner {
    pub fn new() -> Self {
        Self {
            parser_registry: ParserRegistry::new(),
        }
    }

    pub fn scan_directory(&self, dir: &Path, extensions: &[&str]) -> Result<(Vec<Entity>, Vec<ImportEdge>), ScanError> {
        let mut entities = Vec::new();
        let mut imports = Vec::new();

        for entry in WalkDir::new(dir)
            .follow_links(true)
            .into_iter()
            .filter_map(|e| e.ok())
        {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }

            let ext = path.extension()
                .and_then(|e| e.to_str())
                .unwrap_or("");

            if !extensions.contains(&ext) {
                continue;
            }

            let relative = path.strip_prefix(dir)
                .unwrap_or(path)
                .to_string_lossy()
                .replace('\\', "/")
                .to_string();

            let language = match detect_language(&relative) {
                Some(l) => l,
                None => continue,
            };

            let source = match std::fs::read_to_string(path) {
                Ok(s) => s,
                Err(_) => continue,
            };

            let file_entities = self.parser_registry.extract_entities(&source, &relative, language);
            entities.extend(file_entities);
            let file_imports = self.parser_registry.extract_imports(&source, &relative, language);
            imports.extend(file_imports);
        }

        Ok((entities, imports))
    }
}

impl Default for Scanner {
    fn default() -> Self {
        Self::new()
    }
}