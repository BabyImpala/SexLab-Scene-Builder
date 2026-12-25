//! Animation folder names of an OStim pack: the `<name>` in `meshes/actors/<race>/animations/<name>`.
//! The import fills the AnimDirName only when there is exactly one.

use std::io;
use std::path::{Path, PathBuf};

/// Distinct animation folder names under `pack`, compared without case; the first spelling found is kept.
pub fn animation_folders(pack: &Path) -> io::Result<Vec<String>> {
    let mut names: Vec<String> = Vec::new();
    let mut stack = vec![pack.to_path_buf()];
    while let Some(dir) = stack.pop() {
        if is_animations_dir(&dir) {
            for child in subdirs(&dir)? {
                let Some(name) = child.file_name().and_then(|n| n.to_str()) else {
                    continue;
                };
                if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                    names.push(name.to_string());
                }
            }
            continue;
        }
        stack.extend(subdirs(&dir)?);
    }
    names.sort_by_key(|n| n.to_ascii_lowercase());
    Ok(names)
}

/// The `meshes` folder of the nearest folder above `path` that has one: the data root `path` sits in.
pub fn meshes_above(path: &Path) -> Option<PathBuf> {
    path.ancestors()
        .skip(1)
        .find_map(|dir| subdirs(dir).ok()?.into_iter().find(|d| is_named(d, "meshes")))
}

/// `.../meshes/actors/<race>/animations`, with any option folder above it.
fn is_animations_dir(dir: &Path) -> bool {
    if !is_named(dir, "animations") {
        return false;
    }
    let actors = dir.parent().and_then(Path::parent);
    let meshes = actors.and_then(Path::parent);
    matches!((actors, meshes), (Some(a), Some(m)) if is_named(a, "actors") && is_named(m, "meshes"))
}

fn is_named(path: &Path, name: &str) -> bool {
    path.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))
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

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/import/anim_dir.rs"]
mod tests;
