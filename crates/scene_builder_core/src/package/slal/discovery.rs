//! Finds a SLAL pack's JSON file and related FNIS lists / `sources.txt` on disk. No parsing.

use std::{
    fs,
    io::BufReader,
    path::{Path, PathBuf},
};

use super::super::constants::SLR_REGISTRY_DIR;
use super::repair::keywords;

/// Directory-walk depth cap shared by the recursive SLAL file collectors.
const MAX_WALK_DEPTH: usize = 10;

/// Find a direct child of `dir` matching `name` case-insensitively and return its path.
/// Real packs ship `Meshes`/`Actors`/`Animations` (capitalized, the Skyrim-mod convention);
/// a plain `dir.join(name)` only works by luck on case-insensitive filesystems (Windows).
/// On Linux/Android this must walk the real entries instead of assuming exact casing.
fn find_child_ci(dir: &Path, name: &str) -> Option<PathBuf> {
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let is_match = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(name));
        if is_match {
            return Some(path);
        }
    }
    None
}

/// Case-insensitively resolve `meshes/actors/character/animations` under `pack_dir`.
fn resolve_anim_dir_parent(pack_dir: &Path) -> Option<PathBuf> {
    let meshes = find_child_ci(pack_dir, "meshes")?;
    let actors = find_child_ci(&meshes, "actors")?;
    let character = find_child_ci(&actors, "character")?;
    find_child_ci(&character, "animations")
}

/// Check if a JSON file contains an animations array.
fn json_has_animations_array(path: &Path) -> bool {
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    let Ok(v) = serde_json::from_reader::<_, serde_json::Value>(BufReader::new(file)) else {
        return false;
    };
    v.get("animations")
        .and_then(|a| a.as_array())
        .is_some_and(|a| !a.is_empty())
}

/// Prefer root `*.json`, then Registry Source `*.slsb.json`, then any nested SLAL JSON.
pub fn find_slal_json(dir: &Path) -> Result<PathBuf, String> {
    let mut root_candidates = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("json"))
                && json_has_animations_array(&path)
            {
                root_candidates.push(path);
            }
        }
    }
    if let Some(p) = root_candidates.into_iter().next() {
        return Ok(p);
    }

    let registry = dir.join(SLR_REGISTRY_DIR).join("Source");
    if registry.is_dir() {
        if let Ok(entries) = fs::read_dir(&registry) {
            let mut found = Vec::new();
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or_default()
                    .to_ascii_lowercase();
                if path.is_file()
                    && (name.ends_with(".slsb.json") || name.ends_with(".json"))
                    && json_has_animations_array(&path)
                {
                    found.push(path);
                }
            }
            if let Some(p) = found.into_iter().next() {
                return Ok(p);
            }
        }
    }

    let mut nested = Vec::new();
    collect_json_with_animations(dir, &mut nested, 0)?;
    nested.into_iter().next().ok_or_else(|| {
        format!(
            "No SLAL JSON with an animations array found under {}",
            dir.display()
        )
    })
}

/// Recursively collect JSON files containing animations arrays.
fn collect_json_with_animations(
    dir: &Path,
    out: &mut Vec<PathBuf>,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_WALK_DEPTH {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_json_with_animations(&path, out, depth + 1)?;
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("json"))
            && json_has_animations_array(&path)
        {
            out.push(path);
        }
    }
    Ok(())
}

/// Collect FNIS list files and source.txt files from a SLAL pack directory.
pub fn collect_slal_enrich_files(
    dir: &Path,
    fnis_lists: &mut Vec<PathBuf>,
    source_files: &mut Vec<PathBuf>,
) -> Result<(), String> {
    collect_slal_enrich_files_rec(dir, fnis_lists, source_files, 0)
}

/// Recursive implementation of collect_slal_enrich_files.
fn collect_slal_enrich_files_rec(
    dir: &Path,
    fnis_lists: &mut Vec<PathBuf>,
    source_files: &mut Vec<PathBuf>,
    depth: usize,
) -> Result<(), String> {
    if depth > MAX_WALK_DEPTH {
        return Ok(());
    }
    let entries = fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            collect_slal_enrich_files_rec(&path, fnis_lists, source_files, depth + 1)?;
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if name.starts_with("fnis_") && name.ends_with("_list.txt") {
            fnis_lists.push(path);
        } else if name == "sources.txt" || (name.contains("sources") && name.ends_with(".txt")) {
            source_files.push(path);
        }
    }
    Ok(())
}

/// resolves a SLAL pack's `AnimDirName`, which is what the FNIS AnimList/behavior
/// files actually reference, as opposed to whatever the JSON's own `name` field
/// happens to hold (editors routinely ship these mismatched or stale).
///
/// Resolution order:
/// 1. Find a `source_files` entry whose file stem matches `json_path`'s stem
///    case-insensitively, and search it for an `anim_dir("...")` directive.
/// 2. Otherwise, look under `pack_dir/meshes/actors/character/animations`: if it contains
///    exactly one subdirectory, use that; else if a subdirectory named after the JSON's stem
///    exists, use that.
pub fn resolve_anim_dir_name(
    pack_dir: &Path,
    json_path: &Path,
    source_files: &[PathBuf],
) -> Option<String> {
    let json_base_name = json_path.file_stem()?.to_str()?;

    for source_path in source_files {
        let matches_stem = source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|stem| stem.eq_ignore_ascii_case(json_base_name));
        if !matches_stem {
            continue;
        }
        let Ok(text) = fs::read_to_string(source_path) else {
            continue;
        };
        for line in text.lines() {
            if let Some(caps) = keywords::dir_name_pattern().captures(line) {
                if let Some(m) = caps.get(1) {
                    return Some(m.as_str().to_string());
                }
            }
        }
    }

    let anim_dir_path = resolve_anim_dir_parent(pack_dir)?;
    let dirs: Vec<String> = fs::read_dir(&anim_dir_path)
        .ok()?
        .flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    if dirs.len() == 1 {
        return Some(dirs.into_iter().next().unwrap());
    }
    // Case-insensitive match against the JSON stem, but return the folder's real
    // on-disk name (its actual casing), not `json_base_name` — those can differ.
    if let Some(hit) = find_child_ci(&anim_dir_path, json_base_name) {
        return hit.file_name()?.to_str().map(str::to_string);
    }
    None
}
