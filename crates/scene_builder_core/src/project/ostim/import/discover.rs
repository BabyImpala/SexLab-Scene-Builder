//! Finds scene roots and their node files.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::project::ostim::import::anim_dir;

const SCENES_PATH: [&str; 4] = ["skse", "plugins", "ostim", "scenes"];

pub struct SceneRoot {
    /// Folder holding `SKSE/`, relative to the pack. Empty unless the pack has FOMOD options.
    pub option: PathBuf,
    /// The `SKSE/Plugins/OStim/scenes` folder itself. Node paths are kept relative to it.
    pub dir: PathBuf,
    pub files: Vec<PathBuf>,
}

/// Every `SKSE/Plugins/OStim/scenes` folder under `pack`, in path order.
pub fn scene_roots(pack: &Path) -> io::Result<Vec<SceneRoot>> {
    let mut roots = Vec::new();
    let mut stack = vec![pack.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if let Some(option) = option_of(&dir) {
            let option = option.strip_prefix(pack).unwrap_or(&option).to_path_buf();
            let mut files = Vec::new();
            node_files(&dir, &mut files)?;
            roots.push(SceneRoot { option, dir, files });
            continue;
        }
        for entry in std::fs::read_dir(&dir)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                stack.push(entry.path());
            }
        }
    }
    roots.sort_by(|a, b| a.option.cmp(&b.option));
    Ok(roots)
}

/// The pack folders of `input`, or `None` when it is not a folder with OStim scenes.
pub fn find_packs(input: &Path) -> io::Result<Option<Vec<PathBuf>>> {
    if !input.is_dir() || scene_roots(input)?.is_empty() {
        return Ok(None);
    }
    pack_dirs(input).map(Some)
}

/// Every folder under `dir` (or `dir` itself) that holds OStim scenes in its own `SKSE`, in path
/// order. Fewer than two means `dir` is imported as one pack.
pub fn pack_dirs(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut packs = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        if is_pack(&current)? {
            packs.push(current);
        } else {
            stack.extend(subdirs(&current)?);
        }
    }
    if packs.len() < 2 {
        return Ok(vec![dir.to_path_buf()]);
    }
    packs.sort();
    Ok(packs)
}

/// Groups pack folders that share an AnimDir Name, so each group imports as one package. A folder whose
/// animations are not exactly one folder stays a group of its own. Groups keep the order of `dirs`; a
/// group is named after its AnimDir Name, or the folder name when it has none.
pub fn group_by_anim_dir(dirs: Vec<PathBuf>) -> io::Result<Vec<(Vec<PathBuf>, String)>> {
    let mut groups: Vec<(Vec<PathBuf>, String)> = Vec::new();
    let mut by_anim_dir: HashMap<String, usize> = HashMap::new();
    for dir in dirs {
        let asset_root = if is_add_on(&dir)? {
            dir.parent().unwrap_or(&dir).to_path_buf()
        } else {
            dir.clone()
        };
        let anim_dirs = anim_dir::animation_folders(&asset_root)?;
        if let [anim_dir] = anim_dirs.as_slice() {
            let key = anim_dir.to_ascii_lowercase();
            match by_anim_dir.get(&key) {
                Some(&index) => groups[index].0.push(dir),
                None => {
                    by_anim_dir.insert(key, groups.len());
                    groups.push((vec![dir], anim_dir.clone()));
                }
            }
        } else {
            let name = dir
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            groups.push((vec![dir], name));
        }
    }
    Ok(groups)
}

/// `dir` is an add-on option: it holds scenes but no animation folder of its own, and it sits next to
/// a folder that has animations (the install whose meshes it relies on).
pub fn is_add_on(dir: &Path) -> io::Result<bool> {
    let Some(parent) = dir.parent() else {
        return Ok(false);
    };
    if !has_scenes(dir)? || !anim_dir::animation_folders(dir)?.is_empty() {
        return Ok(false);
    }
    for sib in subdirs(parent)? {
        if sib.as_path() != dir && !anim_dir::animation_folders(&sib)?.is_empty() {
            return Ok(true);
        }
    }
    Ok(false)
}

/// An `SKSE` folder without OStim scenes does not make a pack.
fn is_pack(dir: &Path) -> io::Result<bool> {
    for skse in subdirs(dir)?.iter().filter(|p| is_named(p, "skse")) {
        if has_scenes(skse)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn has_scenes(dir: &Path) -> io::Result<bool> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if option_of(&dir).is_some() {
            let mut files = Vec::new();
            node_files(&dir, &mut files)?;
            if !files.is_empty() {
                return Ok(true);
            }
            continue;
        }
        stack.extend(subdirs(&dir)?);
    }
    Ok(false)
}

fn subdirs(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            dirs.push(entry.path());
        }
    }
    dirs.sort();
    Ok(dirs)
}

fn is_named(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))
}

/// The parent of `SKSE` when `dir` is a scenes folder.
fn option_of(dir: &Path) -> Option<PathBuf> {
    let mut current = dir;
    for expected in SCENES_PATH.iter().rev() {
        if !current.file_name()?.eq_ignore_ascii_case(expected) {
            return None;
        }
        current = current.parent()?;
    }
    Some(current.to_path_buf())
}

/// OStim only loads files ending in lowercase `.json`.
fn node_files(dir: &Path, out: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries = std::fs::read_dir(dir)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<io::Result<Vec<_>>>()?;
    entries.sort();
    for path in entries {
        if path.is_dir() {
            node_files(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/import/discover.rs"]
mod tests;
