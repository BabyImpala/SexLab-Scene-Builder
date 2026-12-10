//! `SceneBuilderApp` integration: opening the preview panel of the stage editor and
//! persisting what the user picks inside it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{Context, ViewportId};

use crate::app_main::app_base::SceneBuilderApp;

use super::loader::start_skeleton_load;
use super::state::{HkxPreview, PreviewState, Shared};
use super::viewport_id::repaint_hook;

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

    /// Expand the preview panel of the open stage editor, creating the preview on first use.
    /// `tab`/`event_idx` is the position and event the user asked about.
    pub(crate) fn open_hkx_preview(&mut self, ctx: &Context, tab: usize, event_idx: usize) {
        let Some(viewport) = self.stage_editor_viewport_id else {
            return;
        };
        self.ensure_hkx_roots_scanned(ctx, viewport);
        {
            let mut snap = self.stage_snapshot.lock().unwrap();
            if let Some(bridge) = &self.stage_editor_bridge {
                if let Ok(mut b) = bridge.lock() {
                    snap.update(&b.editor.draft, b.editor.active_tab);
                    b.preview_open = true;
                }
            }
            snap.active_tab = tab;
            snap.active_event = event_idx;
            snap.version += 1;
        }

        if self.hkx_preview.is_none() {
            let shared = Shared {
                viewport,
                index: self.hkx_index.clone(),
                snapshot: self.stage_snapshot.clone(),
                state: Arc::new(Mutex::new(PreviewState::new())),
            };
            let preferred = self
                .prefs
                .skeleton_hkx
                .as_ref()
                .map(PathBuf::from)
                .filter(|p| p.is_file());
            if let Some(path) = preferred {
                let mut st = shared.state.lock().unwrap();
                start_skeleton_load(&shared, ctx, path, &mut st);
            }
            self.hkx_preview = Some(HkxPreview { shared });
        }
        ctx.request_repaint_of(viewport);
    }

    /// The preview's shared state, for the stage editor window that hosts it.
    pub(crate) fn hkx_preview_shared(&self) -> Option<Shared> {
        self.hkx_preview.as_ref().map(|p| p.shared.clone())
    }

    /// Move the skeleton the user picked inside the preview into the prefs.
    pub(crate) fn poll_hkx_preview(&mut self) {
        let Some(p) = &self.hkx_preview else { return };
        let chosen = p.shared.state.lock().unwrap().chosen_skeleton.take();
        if let Some(path) = chosen {
            self.prefs.skeleton_hkx = Some(path.to_string_lossy().into_owned());
            self.prefs.save();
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
