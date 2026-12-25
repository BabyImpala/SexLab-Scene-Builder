//! Node file -> parsed node. Keys are read with their exact case, as OStim does.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::discover::SceneRoot;

/// Variants found in real packs that OStim ignores.
const IGNORED_KEYS: [&str; 6] = [
    "feetOnGrouond",
    "expressionaction",
    "lookup",
    "lookleft",
    "autoTransition",
    "modPack",
];

pub struct ParsedNode {
    /// File stem, original case.
    pub id: String,
    pub option: PathBuf,
    pub path: PathBuf,
    /// `path` relative to the scenes folder, with `/` separators (for example `Folder/Node.json`).
    pub rel: String,
    pub json: Map<String, Value>,
}

impl ParsedNode {
    pub fn actors(&self) -> impl Iterator<Item = &Map<String, Value>> {
        self.json
            .get("actors")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_object)
    }
}

/// Malformed files are skipped with a warning. Duplicate ids are all kept.
pub fn parse_nodes(roots: &[SceneRoot], warnings: &mut Vec<String>) -> Vec<ParsedNode> {
    let mut nodes = Vec::new();
    let mut ids = HashSet::new();
    for root in roots {
        for path in &root.files {
            let json = match read_object(path) {
                Ok(json) => json,
                Err(error) => {
                    warnings.push(format!("Skipped {}: {error}", path.display()));
                    continue;
                }
            };
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                warnings.push(format!("Skipped {}: unreadable name", path.display()));
                continue;
            };
            if !ids.insert(id.to_ascii_lowercase()) {
                warnings.push(format!("Duplicate id {id}: {}", path.display()));
            }
            let node = ParsedNode {
                id: id.to_string(),
                option: root.option.clone(),
                path: path.clone(),
                rel: relative(&root.dir, path),
                json,
            };
            warn_ignored_keys(&node, warnings);
            nodes.push(node);
        }
    }
    nodes
}

/// `path` under `dir`, with `/` separators.
fn relative(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir)
        .unwrap_or(path)
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn read_object(path: &Path) -> Result<Map<String, Value>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())
}

fn warn_ignored_keys(node: &ParsedNode, warnings: &mut Vec<String>) {
    for key in IGNORED_KEYS {
        if node.json.contains_key(key) || node.actors().any(|actor| actor.contains_key(key)) {
            warnings.push(format!("{}: OStim ignores the key {key}", node.id));
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/import/parse.rs"]
mod tests;
