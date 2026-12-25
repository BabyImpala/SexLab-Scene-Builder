//! OStim entries of the menu bar and of a scene's context menu.

use scene_builder_core::definitions::NanoID;
use scene_builder_core::project::ExportKind;

use crate::app::state::{PendingAction, SceneBuilderApp};

impl SceneBuilderApp {
    pub(crate) fn ostim_import_menu_item(&mut self, ui: &mut egui::Ui) {
        if ui.button("Import OStim…").clicked() {
            self.request_if_clean(PendingAction::ImportOstim);
            ui.close();
        }
    }

    pub(crate) fn ostim_export_menu_item(&mut self, ui: &mut egui::Ui) {
        if ui.button("Export OStim…").clicked() {
            self.request_export(ui.ctx(), ExportKind::OStim);
            ui.close();
        }
    }
}

pub(crate) fn ostim_json_menu_item(ui: &mut egui::Ui, id: &NanoID, to_export: &mut Option<NanoID>) {
    if ui.button("Export OStim JSON…").clicked() {
        *to_export = Some(id.clone());
        ui.close();
    }
}
