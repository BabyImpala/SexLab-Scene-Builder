//! Source pack files. The export writes what it generates and copies only the animation `.hkx`
//! files; the rest is read for the project.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::{fs, io};

use super::anim::is_removed;
use crate::behavior_gen::hkx::copy::copy_files;

pub const ICONS: &str = "Interface/OStim/icons";

/// Copies the source pack's animation `.hkx` files under `meshes/actors` that the pack does not
/// have yet. Animations in `removed` are left out. A game `Data` folder is not a pack, so nothing
/// is copied from one.
pub fn copy_pack_clips(
    source: &Path,
    pack_root: &Path,
    staging: &Path,
    removed: &HashSet<String>,
) -> io::Result<()> {
    if source.join("Skyrim.esm").is_file() {
        return Ok(());
    }
    let mut jobs = Vec::new();
    for actors in find_dirs(source, "meshes/actors") {
        let rel = Path::new("meshes/actors");
        plan_missing(&actors, rel, pack_root, staging, removed, &mut jobs)?;
    }
    copy_files(&jobs)
}

/// Rewrites every `animations` path component to the canonical lowercase spelling, so output
/// never splits into `Animations/` and `animations/` on a case-sensitive disk.
pub fn canonical_rel(rel: &Path) -> PathBuf {
    rel.components()
        .map(|c| {
            let part = c.as_os_str();
            if part.eq_ignore_ascii_case("animations") {
                std::ffi::OsStr::new("animations")
            } else {
                part
            }
        })
        .collect()
}

/// Every `base/rel`, matching each folder name without case. A case-sensitive disk can hold
/// several.
pub fn find_dirs(base: &Path, rel: &str) -> Vec<PathBuf> {
    let mut dirs = vec![base.to_path_buf()];
    for name in rel.split('/') {
        dirs = dirs
            .iter()
            .flat_map(|dir| fs::read_dir(dir).into_iter().flatten().flatten())
            .filter(|e| {
                e.path().is_dir() && e.file_name().to_string_lossy().eq_ignore_ascii_case(name)
            })
            .map(|e| e.path())
            .collect();
    }
    dirs.sort();
    dirs
}

fn plan_missing(
    from: &Path,
    rel: &Path,
    pack_root: &Path,
    staging: &Path,
    removed: &HashSet<String>,
    jobs: &mut Vec<(PathBuf, PathBuf)>,
) -> io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let rel = rel.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            plan_missing(&entry.path(), &rel, pack_root, staging, removed, jobs)?;
            continue;
        }
        let hkx = rel.extension().is_some_and(|e| e.eq_ignore_ascii_case("hkx"));
        let animation = rel
            .components()
            .any(|c| c.as_os_str().eq_ignore_ascii_case("animations"));
        let stem = rel.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        if !hkx || !animation || is_removed(stem, removed) {
            continue;
        }
        let rel = canonical_rel(&rel);
        if pack_root.join(&rel).exists() {
            continue;
        }
        // A staged clip was matched by name alone, so the source's file at this path wins.
        let dest = staging.join(&rel);
        if let Some(dir) = dest.parent() {
            fs::create_dir_all(dir)?;
        }
        jobs.push((entry.path(), dest));
    }
    Ok(())
}

/// The pack's own navigation icons (`Interface/OStim/icons/<path>.dds`), as the paths OStim uses.
pub fn pack_icons(source: &Path) -> Vec<String> {
    let mut icons: Vec<String> =
        pack_icon_files(source).into_iter().map(|(name, _)| name).collect();
    icons.sort();
    icons.dedup();
    icons
}

/// The pack's own navigation icons with their files.
pub fn pack_icon_files(source: &Path) -> Vec<(String, PathBuf)> {
    find_dirs(source, ICONS)
        .iter()
        .flat_map(|dir| dds_files(dir))
        .collect()
}

/// The `.dds` files under `dir`, named by their relative paths without the extension.
pub fn dds_files(dir: &Path) -> Vec<(String, PathBuf)> {
    files_under(dir)
        .into_iter()
        .filter_map(|(file, rel)| {
            let (stem, ext) = rel.rsplit_once('.')?;
            ext.eq_ignore_ascii_case("dds").then(|| (stem.to_string(), file))
        })
        .collect()
}

/// Whether `rel` is a node file, which the export writes itself.
pub fn is_node_file(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    lower.contains("skse/plugins/ostim/scenes/") && lower.ends_with(".json")
}

/// Every file under `dir`, with its path relative to `dir` using `/`.
pub fn files_under(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    let mut stack = vec![(dir.to_path_buf(), String::new())];
    while let Some((dir, prefix)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let rel = format!("{prefix}{}", entry.file_name().to_string_lossy());
            let path = entry.path();
            // The entry's type is already known from the listing. Only links need another look.
            let is_dir = entry
                .file_type()
                .is_ok_and(|t| t.is_dir() || (t.is_symlink() && path.is_dir()));
            if is_dir {
                stack.push((path, format!("{rel}/")));
            } else {
                files.push((path, rel));
            }
        }
    }
    files
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/export/extras.rs"]
mod tests;
