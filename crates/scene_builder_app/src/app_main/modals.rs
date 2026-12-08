use super::app_base::{ExportConfirm, PendingAction, SceneBuilderApp};
use crate::app_prefs::constants;
use crate::ui_base::colors;
use crate::ui_base::sizing;
use crate::ui_element::toasts::ToastKind;
use egui::{Context, RichText};
use scene_builder_core::definitions::NanoID;

/// Body of the "required animation clips" tip shown before the first Pandora export.
fn pandora_clip_warning(ui: &mut egui::Ui, fnis_mod: &str) {
    ui.label(format!(
        "Export writes into a subfolder named {fnis_mod} under the folder you pick.\n\n\
        It writes AnimLists, behavior files, and registry data — not your animation .hkx animation clips.\n\n\
        Copy your animation HKX files into:\n\
        meshes/actors/<race>/animations/{fnis_mod}/\n\n\
        For humans that is usually:\n\
        meshes/actors/character/animations/{fnis_mod}/\n\n\
        Pandora only plays clips that live in the folder the behavior references."
    ));
}

/// Body of the "export merge" warning shown when the target folder is non-empty.
fn export_overwrite_warning(ui: &mut egui::Ui, fnis_mod: &str) {
    ui.label(format!(
        "Export writes into a subfolder named {fnis_mod} and soft-merges with anything already there.\n\n\
        Matching files are overwritten. Other files (such as .hkx animation clips) are kept.\n\n\
        Continue?"
    ));
}

impl SceneBuilderApp {
    pub(crate) fn modals(&mut self, ctx: &Context) {
        if self.show_reset_confirm {
            egui::Window::new("Reset settings")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(
                        "Delete saved preferences and restore defaults? This resets theme, \
                         panel and window sizes, hidden tips and custom tags. Your project \
                         files are not touched.",
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Reset").clicked() {
                            self.show_reset_confirm = false;
                            self.reset_settings(ctx);
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_reset_confirm = false;
                        }
                    });
                });
        }

        if self.show_close_confirm {
            egui::Window::new("Unsaved changes")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("There are unsaved changes. Continue and discard them?");
                    ui.horizontal(|ui| {
                        if ui.button("Discard").clicked() {
                            self.show_close_confirm = false;
                            self.dirty = false;
                            if let Some(action) = self.pending_after_confirm.take() {
                                match action {
                                    PendingAction::Quit => {
                                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                    }
                                    other => self.run_pending(other),
                                }
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.show_close_confirm = false;
                            self.pending_after_confirm = None;
                        }
                    });
                });
        }

        if let Some(confirm) = self.export_confirm.take() {
            let fnis_mod = self.package.fnis_mod_name();
            let mut keep = Some(confirm);
            match keep.as_mut().unwrap() {
                ExportConfirm::Tip { kind, dont_show } => {
                    let kind = *kind;
                    let mut decided: Option<bool> = None;
                    egui::Window::new("Required animation clips for Pandora")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.set_max_width(sizing::MODAL_MAX_W);
                            pandora_clip_warning(ui, &fnis_mod);
                            ui.add_space(sizing::MODAL_BEFORE_CHECKBOX);
                            ui.checkbox(dont_show, "Don't show this tip again on export.");
                            ui.add_space(sizing::MODAL_AFTER_CHECKBOX);
                            ui.horizontal(|ui| {
                                if ui.button("Continue").clicked() {
                                    decided = Some(true);
                                }
                                if ui.button("Cancel").clicked() {
                                    decided = Some(false);
                                }
                            });
                        });
                    if let Some(proceed) = decided {
                        let dont_show = matches!(
                            keep.as_ref(),
                            Some(ExportConfirm::Tip {
                                dont_show: true,
                                ..
                            })
                        );
                        if dont_show {
                            self.prefs.hide_export_clip_tip = true;
                            self.prefs.save();
                        }
                        keep = None;
                        if proceed {
                            self.spawn_export_dialog(kind);
                        }
                    }
                }
                ExportConfirm::Merge {
                    path,
                    kind,
                    dont_show,
                } => {
                    let kind = *kind;
                    let path = path.clone();
                    let mut decided: Option<bool> = None;
                    egui::Window::new("Export merge")
                        .collapsible(false)
                        .resizable(false)
                        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                        .show(ctx, |ui| {
                            ui.set_max_width(sizing::MODAL_MAX_W);
                            export_overwrite_warning(ui, &fnis_mod);
                            ui.add_space(sizing::MODAL_BEFORE_CHECKBOX);
                            ui.checkbox(dont_show, "Don't warn about export overwrites again.");
                            ui.add_space(sizing::MODAL_AFTER_CHECKBOX);
                            ui.horizontal(|ui| {
                                if ui.button("Continue").clicked() {
                                    decided = Some(true);
                                }
                                if ui.button("Cancel").clicked() {
                                    decided = Some(false);
                                }
                            });
                        });
                    if let Some(proceed) = decided {
                        let dont_show = matches!(
                            keep.as_ref(),
                            Some(ExportConfirm::Merge {
                                dont_show: true,
                                ..
                            })
                        );
                        if dont_show {
                            self.prefs.hide_export_merge_warn = true;
                            self.prefs.save();
                        }
                        keep = None;
                        if proceed {
                            self.start_export(path, kind);
                        }
                    }
                }
            }
            self.export_confirm = keep;
        }

        if let Some(scene_id) = self.confirm_delete_scene.clone() {
            let name = self
                .package
                .get_scene(&scene_id)
                .map(|s| {
                    if s.name.is_empty() {
                        s.id.0.clone()
                    } else {
                        s.name.clone()
                    }
                })
                .unwrap_or_default();
            egui::Window::new("Delete scene")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(format!("Delete \"{name}\"? This cannot be undone."));
                    ui.horizontal(|ui| {
                        if ui
                            .button(RichText::new("Delete").color(colors::BTN_DANGER))
                            .clicked()
                        {
                            self.package.discard_scene(&scene_id);
                            self.graph_views.remove(&scene_id);
                            if self.selected_scene.as_ref() == Some(&scene_id) {
                                self.selected_scene = None;
                                self.selected_stage = None;
                            }
                            self.mark_dirty();
                            self.confirm_delete_scene = None;
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_delete_scene = None;
                        }
                    });
                });
        }

        if let Some((scene_id, idx)) = self.confirm_delete_position.clone() {
            let mut decided: Option<bool> = None;
            egui::Window::new("Remove position")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.set_max_width(sizing::MODAL_MAX_W);
                    ui.label(format!("Remove Position {} from this scene?", idx + 1));
                    ui.add_space(sizing::MODAL_AFTER_CHECKBOX);
                    ui.label(
                        RichText::new(
                            "It is removed from every stage in the scene, along with its tags, \
                             offsets and animation files. This cannot be undone.",
                        )
                        .weak(),
                    );
                    ui.add_space(sizing::MODAL_BEFORE_CHECKBOX);
                    ui.horizontal(|ui| {
                        if ui
                            .button(RichText::new("Remove").color(colors::BTN_DANGER))
                            .clicked()
                        {
                            decided = Some(true);
                        }
                        if ui.button("Cancel").clicked() {
                            decided = Some(false);
                        }
                    });
                });
            if let Some(confirm) = decided {
                self.confirm_delete_position = None;
                if confirm {
                    if self.stage_editor.is_some() {
                        self.toasts.push(
                            ctx,
                            ToastKind::Warning,
                            "Can't remove position",
                            "Close the stage editor first.",
                        );
                    } else {
                        self.remove_scene_position(&scene_id, idx);
                    }
                }
            }
        }

        if self.confirm_clear_canvas {
            egui::Window::new("Clear canvas")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label("Remove all stages from this scene? This can be undone.");
                    ui.horizontal(|ui| {
                        if ui.button("Clear").clicked() {
                            self.confirm_clear_canvas = false;
                            if let Some(id) = self.selected_scene.clone() {
                                if let Some(scene) = self.package.get_scene_mut(&id) {
                                    Self::graph_view(&mut self.graph_views, &id).push_undo(scene);
                                    scene.stages.clear();
                                    scene.graph.clear();
                                    scene.root = NanoID::new_nanoid();
                                    self.selected_stage = None;
                                    Self::graph_view(&mut self.graph_views, &id).selected = None;
                                    self.mark_dirty();
                                }
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirm_clear_canvas = false;
                        }
                    });
                });
        }

        if let Some(stage_id) = self.clone_to.clone() {
            let mut close = false;
            let mut target: Option<NanoID> = None;
            egui::Window::new("Clone stage to…")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.add(
                        egui::TextEdit::singleline(&mut self.clone_to_search)
                            .hint_text("Search scenes"),
                    );
                    ui.add_space(sizing::MODAL_SEARCH_SPACING);
                    let needle = self.clone_to_search.to_lowercase();
                    egui::ScrollArea::vertical()
                        .max_height(sizing::MODAL_SCROLL_MAX_H)
                        .show(ui, |ui| {
                            for (id, scene) in &self.package.scenes {
                                if Some(id) == self.selected_scene.as_ref() {
                                    continue;
                                }
                                let name = if scene.name.is_empty() {
                                    id.0.as_str()
                                } else {
                                    scene.name.as_str()
                                };
                                if !needle.is_empty() && !name.to_lowercase().contains(&needle) {
                                    continue;
                                }
                                if ui.selectable_label(false, name).clicked() {
                                    target = Some(id.clone());
                                }
                            }
                        });
                    ui.add_space(sizing::MODAL_CANCEL_SPACING);
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            if let Some(to_scene) = target {
                if let Some(from_scene) = self.selected_scene.clone() {
                    self.clone_stage_to_scene(ctx, &stage_id, &from_scene, &to_scene);
                }
                close = true;
            }
            if close {
                self.clone_to = None;
            }
        }

        if self.show_about {
            egui::Window::new(format!("About {}", constants::APP_TITLE))
                .collapsible(false)
                .resizable(false)
                .open(&mut self.show_about)
                .show(ctx, |ui| {
                    ui.label(format!(
                        "{} {}",
                        constants::APP_TITLE,
                        env!("CARGO_PKG_VERSION")
                    ));
                    ui.label("Apache-2.0 — Scrab and contributors");
                    if ui.link(constants::REPO_URL).clicked() {
                        let _ = open::that(constants::REPO_URL);
                    }
                    ui.separator();
                    ui.label("Third-party: serde-hkx (MIT OR Apache-2.0) for Behavior.hkx packing");
                });
        }

        if self.job.active {
            egui::Window::new(&self.job.title)
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ctx, |ui| {
                    ui.label(&self.job.message);
                    let progress = egui::ProgressBar::new(self.job.fraction)
                        .show_percentage()
                        .animate(true);
                    ui.add(progress);
                });
        }
    }
}
