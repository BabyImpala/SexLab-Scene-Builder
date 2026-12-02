//! Finds animation .hkx files by name.
//!
//! The project only stores an event's file *stem*, never where the file came
//! from, so the preview needs a way back to the file: folders (an imported SLAL
//! pack, an FNIS list folder, the folder of a file you browsed) are scanned in
//! the background into a lowercase-stem -> path map.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use crate::project::fnis_list::parse_fnis_event_files;

const MAX_DEPTH: usize = 10;
const MAX_FILES: usize = 200_000;

/// Cheap to clone; all clones share one index.
#[derive(Clone, Default)]
pub struct HkxIndex {
    /// Lowercase stem -> path, from scanned folders or added files.
    files: Arc<Mutex<HashMap<String, PathBuf>>>,
    /// Lowercase event -> lowercase file stem, from `FNIS_*_List.txt` files found
    /// beside the scanned animations. An event's name is not always its file's name.
    aliases: Arc<Mutex<HashMap<String, String>>>,
    version: Arc<AtomicU64>,
}

/// `Cowgirl_A1_S1`, `cowgirl_a1_s1.HKX` -> `cowgirl_a1_s1`
fn key(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    lower.strip_suffix(".hkx").map(str::to_string).unwrap_or(lower)
}

impl HkxIndex {
    pub fn new() -> Self {
        Self::default()
    }

    /// Bumped whenever the answer to some `lookup` may have changed.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Relaxed)
    }

    pub fn lookup(&self, name: &str) -> Option<PathBuf> {
        let k = key(name);
        if k.is_empty() {
            return None;
        }
        let files = self.files.lock().ok()?;
        // The FNIS list is authoritative: it says which file an event plays.
        if let Ok(aliases) = self.aliases.lock() {
            if let Some(path) = aliases.get(&k).and_then(|stem| files.get(stem)) {
                return Some(path.clone());
            }
        }
        if let Some(path) = files.get(&k) {
            return Some(path.clone());
        }
        // No list was found: accept a file whose name is the event minus a leading
        // prefix (`anubs_abg_a1_s2` -> `abg_a1_s2`), but only if exactly one fits.
        let mut hits = files.iter().filter(|(stem, _)| {
            k.len() > stem.len() && k.ends_with(stem.as_str()) && k.as_bytes()[k.len() - stem.len() - 1] == b'_'
        });
        match (hits.next(), hits.next()) {
            (Some((_, path)), None) => Some(path.clone()),
            _ => None,
        }
    }

    /// Use exactly this file for its own stem.
    pub fn add_file(&self, path: &Path) {
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            if let Ok(mut g) = self.files.lock() {
                g.insert(key(stem), path.to_path_buf());
            }
            self.version.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Scan `dir` for `.hkx` files on a background thread. `on_done` runs on that
    /// thread afterwards (use it to request a repaint).
    pub fn add_dir(&self, dir: &Path, recursive: bool, on_done: impl FnOnce() + Send + 'static) {
        let this = self.clone();
        let dir = dir.to_path_buf();
        std::thread::spawn(move || {
            let (found, lists) = scan(&dir, recursive);
            let mut changed = false;
            if !found.is_empty() {
                if let Ok(mut g) = this.files.lock() {
                    for (k, p) in found {
                        g.entry(k).or_insert(p);
                    }
                }
                changed = true;
            }
            let mut pairs = Vec::new();
            for list in lists {
                // FNIS lists are often Windows-1252, so don't insist on UTF-8.
                if let Ok(bytes) = std::fs::read(&list) {
                    pairs.extend(parse_fnis_event_files(&String::from_utf8_lossy(&bytes)));
                }
            }
            if !pairs.is_empty() {
                if let Ok(mut g) = this.aliases.lock() {
                    for (event, stem) in pairs {
                        g.entry(event).or_insert(stem.to_ascii_lowercase());
                    }
                }
                changed = true;
            }
            if changed {
                this.version.fetch_add(1, Ordering::Relaxed);
            }
            on_done();
        });
    }
}

/// Returns the `.hkx` files found and any `FNIS_*_List.txt` files beside them.
fn scan(root: &Path, recursive: bool) -> (Vec<(String, PathBuf)>, Vec<PathBuf>) {
    let mut out = Vec::new();
    let mut lists = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                if recursive && depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if path.extension().map_or(false, |e| e.eq_ignore_ascii_case("hkx")) {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    out.push((key(stem), path.clone()));
                }
                if out.len() >= MAX_FILES {
                    return (out, lists);
                }
            } else if is_fnis_list(&path) {
                lists.push(path);
            }
        }
    }
    (out, lists)
}

/// `FNIS_<mod>_List.txt`
fn is_fnis_list(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    let lower = name.to_ascii_lowercase();
    lower.starts_with("fnis_") && lower.ends_with("_list.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_ignore_case_and_extension() {
        assert_eq!(key("Cowgirl_A1_S1"), "cowgirl_a1_s1");
        assert_eq!(key(" cowgirl_A1_S1.HKX "), "cowgirl_a1_s1");
    }

    #[test]
    fn event_resolves_through_fnis_list_and_prefix_fallback() {
        let dir = std::env::temp_dir().join(format!("hkx_idx_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("ABG_A1_S2.hkx"), b"").unwrap();
        std::fs::write(dir.join("Other_A1_S1.hkx"), b"").unwrap();
        std::fs::write(
            dir.join("FNIS_Anubs Bigguy_List.txt"),
            "+ Anubs_ABG_A1_S2 ABG_A1_S2.hkx \r\n",
        )
        .unwrap();
        let (files, lists) = scan(&dir, true);
        assert_eq!(files.len(), 2);
        assert_eq!(lists.len(), 1);

        let idx = HkxIndex::new();
        idx.files.lock().unwrap().extend(files);
        // fallback only (no list parsed yet)
        assert!(idx.lookup("Anubs_ABG_A1_S2").is_some());
        assert!(idx.lookup("Unrelated_A1_S9").is_none());
        // via list
        for list in lists {
            for (e, s) in parse_fnis_event_files(&std::fs::read_to_string(list).unwrap()) {
                idx.aliases.lock().unwrap().insert(e, s.to_ascii_lowercase());
            }
        }
        let hit = idx.lookup(" Anubs_ABG_A1_S2 ").unwrap();
        assert!(hit.ends_with("ABG_A1_S2.hkx"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
