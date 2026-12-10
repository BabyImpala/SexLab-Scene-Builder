//! Finds animation .hkx files by name.
//!
//! The project only stores an event's file *stem*, never where the file came
//! from, so the preview needs a way back to the file: folders (an imported SLAL
//! pack, an FNIS list folder, the folder of a file you browsed) are scanned in
//! the background into a lowercase-stem -> path map.

#[cfg(test)]
#[path = "../../../tests/unit/hkx_index.rs"]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

const MAX_DEPTH: usize = 10;
const MAX_FILES: usize = 200_000;

/// Cheap to clone; all clones share one index.
#[derive(Clone, Default)]
pub struct HkxIndex {
    /// Lowercase stem -> path, from scanned folders or added files.
    files: Arc<Mutex<HashMap<String, PathBuf>>>,
    version: Arc<AtomicU64>,
}

/// `Cowgirl_A1_S1`, `cowgirl_a1_s1.HKX` -> `cowgirl_a1_s1`
fn key(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    lower
        .strip_suffix(".hkx")
        .map(str::to_string)
        .unwrap_or(lower)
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
        let g = self.files.lock().ok()?;
        g.get(&k).cloned()
    }

    /// Up to `limit` known stems (original on-disk casing) whose name contains `query`,
    /// closest (prefix) matches first, then by length. Empty `query` returns nothing.
    pub fn suggest(&self, query: &str, limit: usize) -> Vec<String> {
        let q = key(query);
        if q.is_empty() || limit == 0 {
            return Vec::new();
        }
        let Ok(g) = self.files.lock() else {
            return Vec::new();
        };
        let mut starts: Vec<String> = Vec::new();
        let mut contains: Vec<String> = Vec::new();
        for (k, path) in g.iter() {
            if k == &q {
                continue;
            }
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(k.as_str())
                .to_string();
            if k.starts_with(&q) {
                starts.push(name);
            } else if k.contains(&q) {
                contains.push(name);
            }
        }
        let by_len_then_name = |a: &String, b: &String| a.len().cmp(&b.len()).then_with(|| a.cmp(b));
        starts.sort_by(by_len_then_name);
        contains.sort_by(by_len_then_name);
        starts.truncate(limit);
        if starts.len() < limit {
            contains.truncate(limit - starts.len());
            starts.extend(contains);
        }
        starts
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
            let found = scan(&dir, recursive);
            if !found.is_empty() {
                if let Ok(mut g) = this.files.lock() {
                    for (k, p) in found {
                        g.entry(k).or_insert(p);
                    }
                }
                this.version.fetch_add(1, Ordering::Relaxed);
            }
            on_done();
        });
    }
}

fn scan(root: &Path, recursive: bool) -> Vec<(String, PathBuf)> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in rd.flatten() {
            let path = entry.path();
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_dir() {
                if recursive && depth < MAX_DEPTH {
                    stack.push((path, depth + 1));
                }
            } else if path
                .extension()
                .map_or(false, |e| e.eq_ignore_ascii_case("hkx"))
            {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    out.push((key(stem), path.clone()));
                }
                if out.len() >= MAX_FILES {
                    return out;
                }
            }
        }
    }
    out
}
