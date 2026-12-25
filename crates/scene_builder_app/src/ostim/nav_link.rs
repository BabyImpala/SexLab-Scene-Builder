//! Strip under the graph for the selected link: the label, priority, icon and border an OStim
//! navigation carries, and adding the link back.

use std::collections::HashMap;
use std::time::Instant;

use egui::RichText;
use scene_builder_core::definitions::NanoID;
use scene_builder_core::project::ostim::nav::LinkEnd;
use scene_builder_core::project::ostim::nav_edit::{
    LinkMeta, add_link, outgoing_links, remove_link, resolve_link, write_link,
};
use scene_builder_core::project::package::scene::stage::Stage;

use crate::app::state::SceneBuilderApp;
use crate::config::constants;
use crate::graph::nodes::layout::ensure_graph_node;
use crate::ostim::icon_cache::IconCache;
use crate::theme::colors;

impl SceneBuilderApp {
    /// Call before the canvas is drawn: it reserves a strip at the bottom while a link is selected.
    pub(crate) fn nav_link_panel(&mut self, ui: &mut egui::Ui, scene_id: &NanoID) {
        let view = Self::graph_view(&mut self.graph_views, scene_id);
        let (link, stage) = (view.selected_link.clone(), view.selected.clone());
        let Some((from, to)) = link else {
            if let Some(stage) = stage {
                self.scene_links_panel(ui, scene_id, &stage);
            }
            return;
        };
        self.refresh_icon_cache();
        let Some(scene) = self.package.get_scene(scene_id) else {
            return;
        };
        let (Some(source), Some(target)) = (scene.get_stage(&from), scene.get_stage(&to)) else {
            return;
        };
        let icons = self.icon_choices();
        let original = LinkMeta::read(source, &to);
        let mut meta = original.clone();
        let source_name = source.name.clone();
        let target_name = target.name.clone();
        let can_return = !scene.graph.get(&to).is_some_and(|n| n.dest.contains(&from));
        let muted = colors::text_muted(ui.visuals().dark_mode);

        let mut reset = false;
        let mut add_return = false;
        egui::Panel::bottom(("nav_link_panel", scene_id.0.as_str())).show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("Link  {source_name} \u{2192} {target_name}")).strong(),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .button("Reset")
                        .on_hover_text(
                            "Clear the label, priority, icon and border. Export uses the defaults.",
                        )
                        .clicked()
                    {
                        reset = true;
                    }
                    if ui
                        .add_enabled(can_return, egui::Button::new("Add return link"))
                        .on_hover_text("Link the destination back to this stage")
                        .clicked()
                    {
                        add_return = true;
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Description").color(muted));
                ui.add(
                    egui::TextEdit::singleline(&mut meta.description)
                        .hint_text("Destination's node id")
                        .desired_width(170.0),
                )
                .on_hover_text(DESCRIPTION_HINT);
                ui.label(RichText::new("Priority").color(muted));
                let mut priority = meta.priority.unwrap_or(0);
                if ui.add(egui::DragValue::new(&mut priority).speed(10.0)).changed() {
                    meta.priority = Some(priority);
                }
                ui.label(RichText::new("Icon").color(muted));
                self.ostim.icons.show(ui, &meta.icon);
                ui.add(
                    egui::TextEdit::singleline(&mut meta.icon)
                        .hint_text("OStim/\u{2026}")
                        .desired_width(170.0),
                );
                ui.menu_button("\u{25be}", |ui| {
                    icon_list(ui, &mut meta.icon, &icons, &mut self.ostim.icons)
                });
                ui.label(RichText::new("Border #").color(muted));
                border_field(ui, &mut meta.border);
            });
            ui.add_space(4.0);
        });

        if reset {
            meta = LinkMeta::default();
        }
        if meta != original {
            self.apply_link_meta(scene_id, &from, &to, &meta);
        }
        if add_return {
            self.add_return_link(scene_id, &from, &to);
        }
    }

    /// The imported pack's own icons, then those of the OStim library.
    fn icon_choices(&self) -> Vec<String> {
        let mut icons: Vec<String> = self
            .package
            .ostim
            .get("icons")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        for icon in self.ostim.library.icons.keys() {
            if !icons.contains(icon) {
                icons.push(icon.clone());
            }
        }
        icons
    }

    fn refresh_icon_cache(&mut self) {
        let source = self.package.ostim.get("source").and_then(|v| v.as_str());
        self.ostim
            .icons
            .refresh(source.unwrap_or_default(), &self.ostim.library);
    }

    fn apply_link_meta(&mut self, scene_id: &NanoID, from: &NanoID, to: &NanoID, meta: &LinkMeta) {
        self.edit_stage_links(scene_id, from, Some(to), |stage| meta.write(stage, to));
    }

    /// Applies `edit` to a stage and records it for undo. Edits that share a `burst` key in quick
    /// succession are one undo step.
    fn edit_stage_links(
        &mut self,
        scene_id: &NanoID,
        stage_id: &NanoID,
        burst: Option<&NanoID>,
        edit: impl FnOnce(&mut Stage) -> serde_json::Result<()>,
    ) {
        let Some(scene) = self.package.get_scene_mut(scene_id) else {
            return;
        };
        let tags = scene.tags.clone();
        let Some(stage) = scene.get_stage_mut(stage_id) else {
            return;
        };
        let before = stage.clone();
        let result = edit(stage);
        if let Err(error) = result {
            self.status = format!("Link not updated: {error}");
            return;
        }
        let same_burst = burst.is_some_and(|key| {
            matches!(
                &self.nav_edit_stamp,
                Some((s, k, at))
                    if s == stage_id && k == key
                        && at.elapsed().as_secs_f64() < constants::UNDO_COALESCE_IDLE_S * 2.0
            )
        });
        if !same_burst {
            self.history
                .record_stage_update(scene_id.clone(), tags, vec![before], &self.package);
        }
        self.nav_edit_stamp = burst.map(|key| (stage_id.clone(), key.clone(), Instant::now()));
        self.mark_dirty();
    }

    /// A collapsed section for the selected stage: its links to stages in other scenes.
    fn scene_links_panel(&mut self, ui: &mut egui::Ui, scene_id: &NanoID, stage_id: &NanoID) {
        let Some(stage) = self.package.get_scene(scene_id).and_then(|s| s.get_stage(stage_id))
        else {
            return;
        };
        let links = outgoing_links(stage);
        let stage_name = stage.name.clone();
        let entry_scene = self.package.get_scene(scene_id).filter(|s| s.root == *stage_id);
        let is_root = entry_scene.is_some();
        let original_entries: Vec<String> = entry_scene
            .and_then(|s| s.ostim.get("entry_nodes"))
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        // Stored OStim ids of the project's stages, to resolve links that name them.
        let known: HashMap<String, NanoID> = self
            .package
            .scenes
            .values()
            .flat_map(|s| &s.stages)
            .filter_map(|s| {
                let id = s.ostim.get("id")?.as_str()?;
                Some((id.to_ascii_lowercase(), s.id.clone()))
            })
            .collect();
        let mut targets: Vec<(NanoID, String)> = self
            .package
            .scenes
            .values()
            .filter(|s| s.id != *scene_id)
            .flat_map(|s| {
                s.stages
                    .iter()
                    .map(move |t| (t.id.clone(), format!("{} / {}", s.name, t.name)))
            })
            .collect();
        targets.sort_by(|a, b| a.1.cmp(&b.1));
        let icons = self.icon_choices();
        self.refresh_icon_cache();

        let mut changed: Option<(usize, LinkMeta)> = None;
        let mut removed: Option<usize> = None;
        let mut added: Option<NanoID> = None;
        let mut jump: Option<NanoID> = None;
        let mut resolved: Option<(usize, NanoID)> = None;
        let mut entries = original_entries.clone();
        egui::Panel::bottom(("scene_links_panel", scene_id.0.as_str())).show(ui, |ui| {
            egui::CollapsingHeader::new(format!(
                "Links from {stage_name} to other scenes ({}){}",
                links.len(),
                if is_root { " and entry nodes" } else { "" }
            ))
            .id_salt("scene_links")
            .show(ui, |ui| {
                egui::ScrollArea::vertical().max_height(160.0).show(ui, |ui| {
                    for (index, link) in &links {
                        let name = match &link.end {
                            LinkEnd::Ostim(id) => id.clone(),
                            LinkEnd::Stage(id) => targets
                                .iter()
                                .find(|(t, _)| t == id)
                                .map_or_else(|| "removed stage".into(), |(_, n)| n.clone()),
                        };
                        let mut meta = LinkMeta::of_link(link);
                        let original = meta.clone();
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("\u{2192} {name}")).strong());
                            match &link.end {
                                LinkEnd::Stage(id) => {
                                    if ui.small_button("Go").clicked() {
                                        jump = Some(id.clone());
                                    }
                                }
                                LinkEnd::Ostim(id) => {
                                    if let Some(found) = known.get(&id.to_ascii_lowercase()) {
                                        if ui.small_button("Resolve").clicked() {
                                            resolved = Some((*index, found.clone()));
                                        }
                                    }
                                }
                            }
                            ui.add(
                                egui::TextEdit::singleline(&mut meta.description)
                                    .hint_text("Description")
                                    .desired_width(150.0),
                            )
                            .on_hover_text(DESCRIPTION_HINT);
                            let mut priority = meta.priority.unwrap_or(0);
                            if ui.add(egui::DragValue::new(&mut priority).speed(10.0)).changed() {
                                meta.priority = Some(priority);
                            }
                            self.ostim.icons.show(ui, &meta.icon);
                            ui.add(
                                egui::TextEdit::singleline(&mut meta.icon)
                                    .hint_text("Icon")
                                    .desired_width(150.0),
                            );
                            ui.push_id(index, |ui| {
                                ui.menu_button("\u{25be}", |ui| {
                                    icon_list(ui, &mut meta.icon, &icons, &mut self.ostim.icons)
                                });
                            });
                            border_field(ui, &mut meta.border);
                            if ui.button("Remove").clicked() {
                                removed = Some(*index);
                            }
                        });
                        if meta != original {
                            changed = Some((*index, meta));
                        }
                    }
                });
                egui::ComboBox::from_id_salt("add_scene_link")
                    .selected_text("Add link to\u{2026}")
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        for (id, name) in &targets {
                            if ui.selectable_label(false, name).clicked() {
                                added = Some(id.clone());
                            }
                        }
                    });
                if is_root {
                    entry_list(ui, &mut entries);
                }
            });
        });

        if entries != original_entries {
            if let Some(scene) = self.package.get_scene_mut(scene_id) {
                if entries.is_empty() {
                    scene.ostim.remove("entry_nodes");
                } else {
                    scene.ostim.insert("entry_nodes".into(), entries.into());
                }
                self.mark_dirty();
            }
        }
        if let Some((index, target)) = resolved {
            self.edit_stage_links(scene_id, stage_id, None, |stage| {
                resolve_link(stage, index, &target)
            });
        }
        if let Some(target) = jump {
            self.jump_to_stage(&target);
        }
        if let Some((index, meta)) = changed {
            self.edit_stage_links(scene_id, stage_id, Some(stage_id), |stage| {
                write_link(stage, index, &meta)
            });
        }
        if let Some(index) = removed {
            self.edit_stage_links(scene_id, stage_id, None, |stage| remove_link(stage, index));
        }
        if let Some(target) = added {
            self.edit_stage_links(scene_id, stage_id, None, |stage| {
                add_link(stage, &target, &LinkMeta::default())
            });
        }
    }

    /// Opens the scene that holds `stage_id` and selects the stage.
    fn jump_to_stage(&mut self, stage_id: &NanoID) {
        let Some(scene_id) = self
            .package
            .scenes
            .values()
            .find(|s| s.get_stage(stage_id).is_some())
            .map(|s| s.id.clone())
        else {
            return;
        };
        self.select_scene(scene_id.clone());
        self.selected_stage = Some(stage_id.clone());
        let view = Self::graph_view(&mut self.graph_views, &scene_id);
        view.selected = Some(stage_id.clone());
        view.selected_link = None;
    }

    /// Links `to` back to `from`, so the player can go both ways.
    fn add_return_link(&mut self, scene_id: &NanoID, from: &NanoID, to: &NanoID) {
        let Some(scene) = self.package.get_scene_mut(scene_id) else {
            return;
        };
        Self::graph_view(&mut self.graph_views, scene_id).push_undo(scene);
        ensure_graph_node(scene, to, 0);
        if let Some(node) = scene.graph.get_mut(to) {
            if !node.dest.contains(from) {
                node.dest.push(from.clone());
            }
        }
        scene.refresh_has_warnings();
        self.mark_dirty();
    }
}

const DESCRIPTION_HINT: &str = "Text on the button, under the destination's name. {0} and {1} \
become the actors' names.\nEmpty: OStim shows the destination's node id.";

/// OStim accepts six lowercase hex digits and ignores anything else.
fn border_field(ui: &mut egui::Ui, border: &mut String) {
    let field = ui
        .add(
            egui::TextEdit::singleline(border)
                .hint_text("ffffff")
                .desired_width(64.0)
                .char_limit(7),
        )
        .on_hover_text("Border colour as six hex digits. Empty or invalid: white.");
    if field.changed() {
        *border = border.trim_start_matches('#').to_ascii_lowercase();
    }
}

/// Vanilla OStim nodes that new scenes are often entered from.
const COMMON_ENTRIES: [&str; 4] = [
    "OStim3PStandingMFF",
    "OStimChair2PStandingSittingMF",
    "OStimWall2PStandingLeaningMF",
    "OStimTable2PStandingLeaningMF",
];

/// The nodes that lead into this scene. Actor count and furniture must match the scene's.
fn entry_list(ui: &mut egui::Ui, entries: &mut Vec<String>) {
    ui.separator();
    ui.label(RichText::new("Entry nodes").strong()).on_hover_text(
        "OStim nodes that lead into this scene. Match its actor count and furniture.",
    );
    let mut remove = None;
    for (index, entry) in entries.iter().enumerate() {
        ui.horizontal(|ui| {
            ui.label(entry);
            if ui.small_button("\u{2715}").clicked() {
                remove = Some(index);
            }
        });
    }
    if let Some(index) = remove {
        entries.remove(index);
    }
    let id = egui::Id::unique("new_entry_node");
    let mut typed: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut typed)
                .hint_text("OStim node id")
                .desired_width(220.0),
        );
        ui.menu_button("Common", |ui| {
            for name in COMMON_ENTRIES {
                if ui.button(name).clicked() {
                    typed = name.to_string();
                    ui.close();
                }
            }
        });
        if ui.button("Add").clicked() && !typed.trim().is_empty() {
            if !entries.iter().any(|e| e.eq_ignore_ascii_case(typed.trim())) {
                entries.push(typed.trim().to_string());
            }
            typed.clear();
        }
    });
    ui.data_mut(|d| d.insert_temp(id, typed));
}

/// The known icons, filtered by what is typed. Clicking one sets it and
/// closes the menu.
fn icon_list(ui: &mut egui::Ui, icon: &mut String, icons: &[String], cache: &mut IconCache) {
    let id = egui::Id::unique("nav_icon_filter");
    let mut filter: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
    ui.add(
        egui::TextEdit::singleline(&mut filter)
            .hint_text("Filter icons")
            .desired_width(240.0),
    );
    ui.data_mut(|d| d.insert_temp(id, filter.clone()));
    let query = filter.to_lowercase();
    if icons.is_empty() {
        ui.label("Set the OStim Standalone folder in Preferences > OStim.");
    }
    let shown: Vec<&String> = icons
        .iter()
        .filter(|p| query.is_empty() || p.to_lowercase().contains(&query))
        .collect();
    let row_h = ui.spacing().interact_size.y.max(24.0);
    egui::ScrollArea::vertical().max_height(260.0).show_rows(
        ui,
        row_h,
        shown.len(),
        |ui, range| {
            for path in &shown[range] {
                ui.horizontal(|ui| {
                    cache.show(ui, path);
                    if ui.selectable_label(icon == *path, path.as_str()).clicked() {
                        *icon = path.to_string();
                        ui.close();
                    }
                });
            }
        },
    );
}
