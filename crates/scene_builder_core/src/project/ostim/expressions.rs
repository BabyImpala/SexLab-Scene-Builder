//! Expression set names that `expressionOverride` and `underlyingExpression` can refer to: the
//! `sets` of the facial expression files of the OStim library and of the pack's source folder.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::export::extras::{files_under, find_dirs};
use crate::project::package::Package;

pub const FOLDER: &str = "skse/plugins/ostim/facial expressions";
pub const ACTIONS_FOLDER: &str = "skse/plugins/ostim/actions";

/// What the action files say about faces.
#[derive(Debug, Clone, Default)]
pub struct ActionDefs {
    aliases: BTreeMap<String, String>,
    /// Mouth override set per role: actor, target, performer.
    overrides: BTreeMap<String, [Option<String>; 3]>,
}

impl ActionDefs {
    /// The name OStim files `action` under.
    pub fn canonical(&self, action: &str) -> String {
        let action = action.to_ascii_lowercase();
        self.aliases.get(&action).cloned().unwrap_or(action)
    }

    /// Every action with a file, lowercased and sorted. Aliases are not listed.
    pub fn names(&self) -> Vec<String> {
        self.overrides.keys().cloned().collect()
    }

    pub fn mouth_override(&self, action: &str, role: usize) -> Option<&str> {
        self.overrides.get(&self.canonical(action))?.get(role)?.as_deref()
    }

    /// Adds the action files under `folders`. A file is named after its action.
    pub fn read(&mut self, folders: &[PathBuf]) {
        for (file, rel) in folders.iter().flat_map(|dir| files_under(dir)) {
            let rel = rel.to_ascii_lowercase();
            let Some(name) = rel.strip_suffix(".json") else {
                continue;
            };
            let Some(json) = read_json(&file) else {
                continue;
            };
            let aliases = json.get("aliases").and_then(Value::as_array);
            for alias in aliases.into_iter().flatten().filter_map(Value::as_str) {
                self.aliases.insert(alias.to_ascii_lowercase(), name.to_string());
            }
            // Only the roles this file names replace what was read before. A pack file that
            // leaves a role out must not erase the installed override for that role.
            let roles = ["actor", "target", "performer"].map(|role| {
                let set = json.get(role)?.get("expressionOverride")?.as_str()?;
                Some(set.to_ascii_lowercase())
            });
            let entry = self.overrides.entry(name.to_string()).or_insert([None, None, None]);
            for (slot, new) in entry.iter_mut().zip(roles) {
                if new.is_some() {
                    *slot = new;
                }
            }
        }
    }
}

fn read_json(file: &Path) -> Option<Value> {
    let text = fs::read_to_string(file).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

/// The installed action files, with the pack's source folder added.
pub fn action_defs(package: &Package, installed: &ActionDefs) -> ActionDefs {
    let mut defs = installed.clone();
    if let Some(source) = package.ostim.get("source").and_then(Value::as_str) {
        defs.read(&find_dirs(Path::new(source), ACTIONS_FOLDER));
    }
    defs
}

/// The set names the facial expression files under `folders` declare, lowercased.
pub fn folder_sets(folders: &[PathBuf]) -> BTreeSet<String> {
    folders
        .iter()
        .flat_map(|dir| files_under(dir))
        .filter(|(_, rel)| rel.to_ascii_lowercase().ends_with(".json"))
        .filter_map(|(file, _)| fs::read_to_string(file).ok())
        .filter_map(|text| serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).ok())
        .flat_map(|file| {
            let names = file.get("sets").and_then(Value::as_array);
            names
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_ascii_lowercase)
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The actions the facial expression files have a face for, lowercased. The flag is true for the
/// action's target, false for its actor.
pub fn folder_actions(folders: &[PathBuf]) -> BTreeSet<(String, bool)> {
    let mut actions = BTreeSet::new();
    let files = folders.iter().flat_map(|dir| files_under(dir));
    for (file, _) in files.filter(|(_, rel)| rel.to_ascii_lowercase().ends_with(".json")) {
        let Some(json) = fs::read_to_string(file)
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok())
        else {
            continue;
        };
        for (key, target) in [("actionActors", false), ("actionTargets", true)] {
            let names = json.get(key).and_then(Value::as_array);
            for name in names.into_iter().flatten().filter_map(Value::as_str) {
                actions.insert((name.to_ascii_lowercase(), target));
            }
        }
    }
    actions
}

/// `installed` and pack actions that have a face, sorted.
pub fn expression_actions(package: &Package, installed: &[(String, bool)]) -> Vec<(String, bool)> {
    let mut actions: BTreeSet<(String, bool)> = installed.iter().cloned().collect();
    if let Some(source) = package.ostim.get("source").and_then(Value::as_str) {
        actions.extend(folder_actions(&find_dirs(Path::new(source), FOLDER)));
    }
    actions.into_iter().collect()
}

/// `installed` and pack set names, lowercased and sorted. Pack files are read as they are now.
pub fn expression_sets(package: &Package, installed: &[String]) -> Vec<String> {
    let mut sets: BTreeSet<String> = installed.iter().map(|s| s.to_ascii_lowercase()).collect();
    if let Some(source) = package.ostim.get("source").and_then(Value::as_str) {
        sets.extend(folder_sets(&find_dirs(Path::new(source), FOLDER)));
    }
    sets.into_iter().collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/project/ostim/expressions.rs"]
mod tests;
