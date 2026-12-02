use std::sync::{
    {Arc, Mutex},
    atomic::{AtomicBool, Ordering},
};
use egui::{Context, ViewportBuilder, ViewportCommand, ViewportId};
use scene_builder_core::project::NanoID;
use crate::app_main::app_base::SceneBuilderApp;
use crate::ui_base::sizing;
use crate::window_graph::nodes_layout;
use super::editor_form;
use super::editor_states::{StageEditorAction, StageEditorState};

/// Shared state between the main viewport and the stage editor child viewport.
pub(crate) struct StageEditorBridge {
    pub editor: StageEditorState,
    pub custom_tags: Vec<String>,
    pub custom_position_tags: Vec<String>,
    pub pending_action: Option<StageEditorAction>,
}

impl SceneBuilderApp {
    pub(crate) fn open_stage_editor(&mut self, scene_id: &NanoID, stage_id: &NanoID) {
        let Some(scene) = self.package.get_scene(scene_id) else {
            return;
        };
        let Some(stage) = scene.get_stage(stage_id) else {
            return;
        };
        let is_branching = scene
            .graph
            .get(stage_id)
            .map(|n| n.dest.len() > 1)
            .unwrap_or(false);
        let editor = StageEditorState::new(
            scene_id.clone(),
            stage.clone(),
            scene.positions.clone(),
            scene.tags.clone(),
            is_branching,
        );
        self.stage_editor = Some(editor.clone());
        let vp_id = ViewportId::from_hash_of(("stage_editor", stage_id.0.as_str()));
        self.stage_editor_viewport_id = Some(vp_id);
        self.stage_editor_close_signal = Some(Arc::new(AtomicBool::new(false)));
        self.stage_editor_bridge = Some(Arc::new(Mutex::new(StageEditorBridge {
            editor,
            custom_tags: self.prefs.custom_tags.clone(),
            custom_position_tags: self.prefs.custom_position_tags.clone(),
            pending_action: None,
        })));
    }

    /// Register child viewport's render callback (called every frame from main viewport).
    pub(crate) fn maybe_render_stage_editor_viewport(&mut self, ctx: &Context) {
        let Some(vp_id) = self.stage_editor_viewport_id else {
            return;
        };

        // If the close signal was set on a previous frame, the child viewport's
        // callback has already had a chance to send ViewportCommand::Close.
        // Clean up our state now.
        if self.stage_editor_close_signal
            .as_ref()
            .map_or(false, |s| s.load(Ordering::Relaxed))
        {
            self.stage_editor_viewport_id = None;
            self.stage_editor_bridge = None;
            self.stage_editor_close_signal = None;
            return;
        }

        let Some(bridge) = self.stage_editor_bridge.clone() else {
            return;
        };
        let close_signal = self
            .stage_editor_close_signal
            .as_ref()
            .expect("close_signal must exist when bridge does")
            .clone();
        let snapshot = self.stage_snapshot.clone();
        let metrics = sizing::stage_editor_window_metrics();
        ctx.show_viewport_deferred(
            vp_id,
            ViewportBuilder::default()
                .with_title("Edit Stage")
                .with_inner_size(metrics.default_size)
                .with_min_inner_size(metrics.min_size)
                .with_max_inner_size(metrics.default_size)
                .with_resizable(false)
                .with_maximize_button(false)
                .with_always_on_top(),
            move |ctx, _class| {
                // `show_viewport_deferred` hands the callback `Deferred` (a real
                // separate OS window) or `Embedded` (fallback). Both need content
                // drawn — there is nothing to gate on here.
                if close_signal.load(Ordering::Relaxed) {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
                let mut b = bridge.lock().unwrap();
                // User pressed X on the OS window.
                if ctx.input(|i| i.viewport().close_requested()) {
                    b.pending_action = Some(StageEditorAction::Cancel);
                    return;
                }
                egui::CentralPanel::default().show(ctx, |ui| {
                    // Destructure through a single deref of the MutexGuard so each
                    // field below is a plain `&mut T`.
                    let StageEditorBridge {
                        editor,
                        custom_tags,
                        custom_position_tags,
                        pending_action,
                    } = &mut *b;
                    let action = editor_form::editor_form(ui, editor, custom_tags, custom_position_tags);
                    if action != StageEditorAction::None {
                        *pending_action = Some(action);
                    }
                    // Let the HKX preview follow what is being edited (all actors + active tab).
                    let changed = snapshot.lock().map_or(false, |mut s| s.update(&editor.draft, editor.active_tab));
                    if changed {
                        ui.ctx().request_repaint_of(crate::window_preview::viewport_id::preview_id());
                    }
                });
            },
        );
    }

    /// Poll the bridge for actions produced by the child viewport's callback.
    /// Called from the main viewport's update, **after**
    /// `maybe_render_stage_editor_viewport`.
    pub(crate) fn poll_stage_editor_actions(&mut self, ctx: &Context) {
        let bridge = match &self.stage_editor_bridge {
            Some(b) => b.clone(),
            None => return,
        };
        let mut b = bridge.lock().unwrap();
        // Sync custom tag changes back to prefs regardless of action.
        if b.editor.custom_tags_changed {
            b.editor.custom_tags_changed = false;
            self.prefs.custom_tags = b.custom_tags.clone();
            self.prefs.save();
        }
        if b.editor.custom_pos_tags_changed {
            b.editor.custom_pos_tags_changed = false;
            self.prefs.custom_position_tags = b.custom_position_tags.clone();
            self.prefs.save();
        }
        let Some(action) = b.pending_action.take() else {
            return;
        };
        // Opening the preview locks the bridge itself, so it happens after `b` is released.
        let mut preview_request = None;
        match action {
            StageEditorAction::None => {}
            StageEditorAction::Cancel => {
                self.close_stage_editor();
            }
            StageEditorAction::Save => {
                let scene_id = b.editor.scene_id.clone();
                let stage = b.editor.draft.clone();
                let infos = b.editor.positions_info.clone();
                if let Some(scene) = self.package.get_scene_mut(&scene_id) {
                    if let Some(existing) = scene.get_stage_mut(&stage.id) {
                        *existing = stage;
                    } else {
                        let idx = scene.stages.len();
                        nodes_layout::ensure_graph_node(scene, &stage.id, idx);
                        scene.stages.push(stage);
                    }
                    scene.positions = infos;
                    scene.promote_universal_stage_tags();
                    self.mark_dirty();
                    self.status = "Stage saved".into();
                }
                self.close_stage_editor();
            }
            StageEditorAction::PickHkx { tab, event_idx } => {
                self.spawn_position_hkx_dialog(tab, event_idx);
            }
            StageEditorAction::PreviewHkx { tab, event_idx } => {
                preview_request = Some((tab, event_idx));
            }
        }
        drop(b);
        if let Some((tab, event_idx)) = preview_request {
            self.open_hkx_preview(ctx, tab, event_idx);
        }
    }

    /// Signal the child viewport to close.
    pub(crate) fn close_stage_editor(&mut self) {
        self.stage_editor = None;
        if let Some(sig) = &self.stage_editor_close_signal {
            sig.store(true, Ordering::Relaxed);
        }
        // Cleanup happens in maybe_render_stage_editor_viewport on the next frame.
    }
}
