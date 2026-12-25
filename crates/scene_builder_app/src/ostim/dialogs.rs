//! Folder pickers for OStim import and JSON export, and what the OStim pickers return.

use std::path::PathBuf;
use std::thread;

use egui::Context;
use rfd::FileDialog;
use scene_builder_core::definitions::NanoID;

use crate::app::state::{DialogResult, SceneBuilderApp};

pub(crate) enum OstimPick {
    Import(PathBuf),
    ExportJson { path: PathBuf, scene_id: NanoID },
    InstallDir(PathBuf),
}

impl SceneBuilderApp {
    pub(crate) fn handle_ostim_pick(&mut self, ctx: &Context, pick: OstimPick) {
        match pick {
            OstimPick::Import(path) => self.start_ostim_import(path),
            OstimPick::ExportJson { path, scene_id } => self.write_ostim_scene(&path, scene_id),
            OstimPick::InstallDir(path) => self.apply_ostim_dir(ctx, path),
        }
    }

    pub(crate) fn spawn_ostim_import_dialog(&self) {
        let tx = self.dialog_tx.clone();
        thread::spawn(move || {
            let path = FileDialog::new().set_title("Import OStim").pick_folder();
            let _ = match path {
                Some(p) => tx.send(DialogResult::Ostim(OstimPick::Import(p))),
                None => tx.send(DialogResult::Cancelled),
            };
        });
    }

    pub(crate) fn spawn_ostim_json_dialog(&self, scene_id: NanoID) {
        let tx = self.dialog_tx.clone();
        thread::spawn(move || {
            let path = FileDialog::new().set_title("Export OStim JSON").pick_folder();
            let _ = match path {
                Some(path) => tx.send(DialogResult::Ostim(OstimPick::ExportJson {
                    path,
                    scene_id,
                })),
                None => tx.send(DialogResult::Cancelled),
            };
        });
    }
}
