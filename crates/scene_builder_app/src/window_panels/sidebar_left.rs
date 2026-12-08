use crate::app_main::app_base::SceneBuilderApp;
use crate::ui_base::colors;
use crate::ui_base::sizing;
use crate::ui_element::icons;
use crate::ui_element::panel_collapse::{self, Chevron};
use egui::RichText;
use scene_builder_core::definitions::NanoID;

impl SceneBuilderApp {
    /// Left column: package info + scene list. The body is pinned to the panel's width so long
    /// scene names can never make the panel report (and reserve) more width than it was given.
    pub(crate) fn left_panel(&mut self, ui: &mut egui::Ui) {
        sizing::pinned_child(ui, "left_panel_body", |ui| self.left_panel_body(ui));
    }

    fn left_panel_body(&mut self, ui: &mut egui::Ui) {
        // Whole header row is the collapse target, drawn like the right and bottom panels'
        // headers (chevron at the edge, title, hover highlight).
        let header_rect = egui::Rect::from_min_size(
            ui.available_rect_before_wrap().min,
            egui::vec2(ui.available_width(), ui.spacing().interact_size.y),
        );
        let header_resp = ui
            .interact(
                header_rect,
                ui.id().with("left_panel_header"),
                egui::Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text("Hide panel");
        panel_collapse::paint_rail_header(
            ui,
            header_rect,
            "Project & Scenes",
            None,
            Chevron::Left,
            header_resp.hovered(),
        );
        ui.allocate_rect(header_rect, egui::Sense::hover());
        if header_resp.clicked() {
            self.set_left_panel_collapsed(true);
            return;
        }
        ui.add_space(ui.spacing().item_spacing.y);

        let full = ui.available_width();
        let muted = colors::text_muted(ui.visuals().dark_mode);
        for (value, hint) in [
            (&mut self.package.pack_name, "Package Name"),
            (&mut self.package.anim_dir_name, "AnimDir Name"),
            (&mut self.package.pack_author, "Author Name"),
            (&mut self.package.pack_version, "Pack Version"),
        ] {
            if ui
                .add(
                    egui::TextEdit::singleline(value)
                        .hint_text(RichText::new(hint).color(muted).italics())
                        .desired_width(full),
                )
                .changed()
            {
                self.dirty = true;
            }
        }

        ui.separator();

        if ui
            .add(egui::Button::new("+  New Scene").frame(false))
            .clicked()
        {
            self.add_blank_scene();
        }

        let mut to_delete: Option<NanoID> = None;
        let mut to_select: Option<NanoID> = None;
        let count = self.package.scenes.len();
        let header = if count > 0 {
            format!("Scenes ({count})")
        } else {
            "Scenes".to_string()
        };
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::CollapsingHeader::new(RichText::new(header).strong())
                .default_open(true)
                .show(ui, |ui| {
                    for (id, scene) in &self.package.scenes {
                        let selected = self.selected_scene.as_ref() == Some(id);
                        let label = if scene.name.is_empty() {
                            id.0.clone()
                        } else {
                            scene.name.clone()
                        };
                        ui.horizontal(|ui| {
                            // Long scene names get an ellipsis instead of widening the panel.
                            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                            icons::scene_status_icon(
                                ui,
                                scene.has_warnings,
                                sizing::SCENE_STATUS_ICON_SIZE,
                            );
                            let resp = ui.selectable_label(selected, &label).on_hover_text(&label);
                            if resp.clicked() {
                                to_select = Some(id.clone());
                            }
                            resp.context_menu(|ui| {
                                if ui.button("Edit").clicked() {
                                    to_select = Some(id.clone());
                                    ui.close_menu();
                                }
                                if ui
                                    .button(RichText::new("Delete").color(colors::BTN_DANGER))
                                    .clicked()
                                {
                                    to_delete = Some(id.clone());
                                    ui.close_menu();
                                }
                            });
                        });
                    }
                });
        });

        if let Some(id) = to_select {
            self.select_scene(id);
        }
        if let Some(id) = to_delete {
            self.confirm_delete_scene = Some(id);
        }
    }
}
