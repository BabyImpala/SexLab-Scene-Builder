//! `SceneBuilderApp` integration: opening the preview window, registering its
//! viewport every frame, and persisting what the user picks inside it.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{Context, ViewportBuilder, ViewportCommand};

use crate::app_main::app_base::SceneBuilderApp;

use super::dialogs::spawn_skeleton_dialog;
use super::loader::{start_skeleton_load, sync};
use super::state::{HkxPreview, PreviewState, Shared};
use super::view;
use super::viewport_id::{preview_id, repaint_hook};

impl SceneBuilderApp {
    /// Open the preview for the stage being edited (or bring it to the front).
    /// `tab`/`event_idx` is the position and event the user asked about.
    pub(crate) fn open_hkx_preview(&mut self, ctx: &Context, tab: usize, event_idx: usize) {
        if !std::mem::replace(&mut self.hkx_roots_scanned, true) {
            for root in &self.prefs.hkx_roots {
                let dir = PathBuf::from(root);
                if dir.is_dir() {
                    self.hkx_index.add_dir(&dir, true, repaint_hook(ctx));
                }
            }
        }
        {
            let mut snap = self.stage_snapshot.lock().unwrap();
            if let Some(bridge) = &self.stage_editor_bridge {
                if let Ok(b) = bridge.lock() {
                    snap.update(&b.editor.draft, b.editor.active_tab);
                }
            }
            snap.active_tab = tab;
            snap.active_event = event_idx;
            snap.version += 1;
        }

        let closed = self
            .hkx_preview
            .as_ref()
            .map_or(false, |p| p.shared.state.lock().unwrap().closed);
        if closed {
            self.hkx_preview = None;
        }
        if self.hkx_preview.is_some() {
            ctx.send_viewport_cmd_to(preview_id(), ViewportCommand::Focus);
            ctx.request_repaint_of(preview_id());
            return;
        }

        let shared = Shared {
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

    /// Register the preview's child viewport (called every frame).
    pub(crate) fn maybe_render_hkx_preview(&mut self, ctx: &Context) {
        let closed = match &self.hkx_preview {
            Some(p) => p.shared.state.lock().unwrap().closed,
            None => return,
        };
        if closed {
            self.hkx_preview = None;
            return;
        }
        let Some(sh) = self.hkx_preview.as_ref().map(|p| p.shared.clone()) else {
            return;
        };
        ctx.show_viewport_deferred(
            preview_id(),
            ViewportBuilder::default()
                .with_title("HKX Preview")
                .with_inner_size([680.0, 600.0])
                .with_min_inner_size([460.0, 380.0]),
            move |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) {
                    sh.state.lock().unwrap().closed = true;
                    return;
                }
                let mut change_skeleton = false;
                {
                    let mut st = sh.state.lock().unwrap();
                    sync(&sh, &mut st, ctx);
                    view::panel::advance(ctx, &mut st);
                    egui::TopBottomPanel::bottom("hkx_preview_controls").show(ctx, |ui| {
                        change_skeleton = view::panel::controls(ui, &mut st);
                    });
                    egui::CentralPanel::default().show(ctx, |ui| view::draw::canvas(ui, &mut st));
                }
                if change_skeleton {
                    spawn_skeleton_dialog(sh.clone(), ctx.clone());
                }
            },
        );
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
