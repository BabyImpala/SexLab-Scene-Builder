use egui::{Button, Context};
use scene_builder_core::project::ExportKind;

use super::state::{PendingAction, SceneBuilderApp};
use crate::config::constants;

impl SceneBuilderApp {
    pub(crate) fn menu_bar(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Project", |ui| {
                if ui.add(Button::new("New Project").shortcut_text("Ctrl+N")).clicked() {
                    self.request_if_clean(PendingAction::New);
                    ui.close();
                }
                if ui.add(Button::new("Open Project…").shortcut_text("Ctrl+O")).clicked() {
                    self.request_if_clean(PendingAction::Open);
                    ui.close();
                }
                if ui
                    .add_enabled(
                        self.can_save(),
                        Button::new("Save Project").shortcut_text("Ctrl+S"),
                    )
                    .clicked()
                {
                    self.save_project(ctx, false);
                    ui.close();
                }
                if ui.add(Button::new("Save Project As…")).clicked() {
                    self.save_project(ctx, true);
                    ui.close();
                }
                ui.separator();
                if ui.add(Button::new("Preferences…")).clicked() {
                    self.open_preferences();
                    ui.close();
                }
            });
            ui.menu_button("Import", |ui| {
                if ui.button("Import SLAL…").clicked() {
                    self.request_if_clean(PendingAction::ImportSLAL);
                    ui.close();
                }
                self.ostim_import_menu_item(ui);
                if ui.button("Enrich FNIS…").clicked() {
                    self.spawn_enrich_fnis();
                    ui.close();
                }
            });
            ui.menu_button("Export", |ui| {
                if ui.button("Export SLR…").clicked() {
                    self.request_export(ui.ctx(), ExportKind::SLR);
                    ui.close();
                }
                if ui.button("Export SLAL…").clicked() {
                    self.request_export(ui.ctx(), ExportKind::SLAL);
                    ui.close();
                }
                self.ostim_export_menu_item(ui);
                if ui.button("Export All…").clicked() {
                    self.request_export(ui.ctx(), ExportKind::All);
                    ui.close();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("Wiki").clicked() {
                    let _ = open::that(constants::WIKI_URL);
                    ui.close();
                }
                if ui.button("About").clicked() {
                    self.show_about = true;
                    ui.close();
                }
                ui.separator();
                if ui.button("Discord").clicked() {
                    let _ = open::that(constants::DISCORD_URL);
                    ui.close();
                }
                if ui.button("Patreon").clicked() {
                    let _ = open::that(constants::PATREON_URL);
                    ui.close();
                }
                if ui.button("Ko-Fi (Scrab)").clicked() {
                    let _ = open::that(constants::KOFI_URL);
                    ui.close();
                }
                if ui.button("Ko-Fi (Miss Corruption)").clicked() {
                    let _ = open::that(constants::KOFI_MISS_URL);
                    ui.close();
                }
            });
        });
    }
}
