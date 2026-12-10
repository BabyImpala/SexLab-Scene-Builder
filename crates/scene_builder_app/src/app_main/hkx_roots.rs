//! The folders searched for animation `.hkx` files, and keeping `hkx_index` filled from them.
//!
//! Shared by the position fields (existence badge, autocomplete) and the HKX preview, so it
//! lives with the app rather than with either window.

use std::path::PathBuf;

use egui::{Context, ViewportId};

use super::app_base::SceneBuilderApp;
use crate::window_stage::preview::viewport_id::repaint_hook;

impl SceneBuilderApp {
    /// Scan every remembered HKX root into `hkx_index`, once per app run. Called as soon as a
    /// stage editor is open (so filename fields get live existence/autocomplete right away),
    /// not only when the HKX preview panel itself is expanded.
    pub(crate) fn ensure_hkx_roots_scanned(&mut self, ctx: &Context, viewport: ViewportId) {
        if std::mem::replace(&mut self.hkx_roots_scanned, true) {
            return;
        }
        for root in &self.prefs.hkx_roots {
            let dir = PathBuf::from(root);
            if dir.is_dir() {
                self.hkx_index
                    .add_dir(&dir, true, repaint_hook(ctx, viewport));
            }
        }
    }

    /// Search `dir` (recursively) for animation files, in future sessions and, once the
    /// preview has been opened, right now (before that the first open scans every root).
    pub(crate) fn add_hkx_root(&mut self, dir: PathBuf) {
        const MAX_ROOTS: usize = 24;
        if self.hkx_roots_scanned {
            self.hkx_index.add_dir(&dir, true, || {});
        }
        let s = dir.to_string_lossy().into_owned();
        if self.prefs.hkx_roots.iter().any(|r| *r == s) {
            return;
        }
        self.prefs.hkx_roots.push(s);
        let len = self.prefs.hkx_roots.len();
        if len > MAX_ROOTS {
            self.prefs.hkx_roots.drain(..len - MAX_ROOTS);
        }
        self.prefs.save();
    }
}
