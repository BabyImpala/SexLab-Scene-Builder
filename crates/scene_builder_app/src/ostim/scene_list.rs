//! OStim parts of the scene list panel.

use egui::RichText;
use scene_builder_core::definitions::NanoID;
use scene_builder_core::project::package::Package;

use crate::app::state::SceneBuilderApp;
use crate::panels::scene_list::{SceneRow, scene_rows};

impl SceneBuilderApp {
    /// Dropdown to switch between the OStim packs of a folder import.
    pub(crate) fn ostim_pack_dropdown(&mut self, ui: &mut egui::Ui, width: f32) {
        let packs = &self.ostim.packs;
        if packs.candidates.len() <= 1 {
            return;
        }
        let names = packs.candidates.iter().map(|(_, name)| name.clone()).collect();
        let current = packs.current;
        if let Some(idx) = self.candidate_dropdown(ui, width, names, current) {
            self.switch_ostim_candidate(idx);
        }
    }
}

pub(crate) fn addon_label(ui: &mut egui::Ui, package: &Package, color: egui::Color32) {
    if package.ostim.get("add_on").and_then(|v| v.as_bool()) == Some(true) {
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Addon Pack (meshes not owned)").small().color(color));
        });
    }
}

pub(crate) fn ostim_only_section(
    ui: &mut egui::Ui,
    rows: &[SceneRow],
    selected_scene: Option<&NanoID>,
    to_select: &mut Option<NanoID>,
    to_delete: &mut Option<NanoID>,
    to_export: &mut Option<NanoID>,
) {
    if rows.is_empty() {
        return;
    }
    let title = format!("OStim only ({})", rows.len());
    egui::CollapsingHeader::new(RichText::new(title).strong())
        .default_open(false)
        .show(ui, |ui| {
            scene_rows(ui, rows, selected_scene, to_select, to_delete, to_export);
        });
}
