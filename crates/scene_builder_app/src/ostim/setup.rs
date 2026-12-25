//! OStim install folder: its library scan and its preferences page.

use std::path::Path;

use egui::{Context, RichText, ViewportId};
use scene_builder_core::project::ostim::library::{self, OstimLibrary};

use crate::app::state::{DialogResult, SceneBuilderApp};
use crate::config::prefs::Prefs;
use crate::ostim::dialogs::OstimPick;
use crate::ostim::icon_cache::IconCache;
use crate::preferences::form::{path_label, row};
use crate::preferences::state::{PrefsAction, PrefsEditorState};
use crate::widgets::toasts::ToastKind;

pub(crate) fn scan_ostim_library(prefs: &Prefs) -> OstimLibrary {
    OstimLibrary::scan(prefs.ostim_dir.as_deref().map(Path::new))
}

impl SceneBuilderApp {
    pub(crate) fn reload_ostim_library(&mut self) {
        self.ostim.library = scan_ostim_library(&self.prefs);
        self.ostim.icons = IconCache::default();
    }

    /// Whether OStim's install folder is set; a toast says where to set it when not.
    pub(crate) fn require_ostim_dir(&mut self, ctx: &egui::Context) -> bool {
        let dir = self.prefs.ostim_dir.as_deref().map(Path::new);
        let found = dir.is_some_and(library::is_install);
        if !found {
            self.toasts.push(
                ctx,
                ToastKind::Error,
                "OStim Standalone folder needed",
                "Set its install folder in Preferences > OStim.",
            );
        }
        found
    }

    pub(crate) fn spawn_ostim_dir_dialog(&self, ctx: &Context) {
        let tx = self.dialog_tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let path = rfd::FileDialog::new()
                .set_title("Choose OStim Standalone folder")
                .pick_folder();
            let _ = match path {
                Some(p) => tx.send(DialogResult::Ostim(OstimPick::InstallDir(p))),
                None => tx.send(DialogResult::Cancelled),
            };
            ctx.request_repaint_of(ViewportId::ROOT);
        });
    }
}

pub(crate) fn ostim_page(
    ui: &mut egui::Ui,
    state: &mut PrefsEditorState,
    action: &mut PrefsAction,
) {
    row(
        ui,
        "OStim Standalone folder",
        "The install folder of OStim Standalone, the one with OStim.esp. Required for OStim export; its icons and expressions fill the lists.",
        |ui| {
            let chosen = state.draft.ostim_dir.is_some();
            if ui.add_enabled(chosen, egui::Button::new("Clear")).clicked() {
                state.draft.ostim_dir = None;
            }
            if ui.button("Browse…").clicked() {
                *action = PrefsAction::PickOstimDir;
            }
        },
    );
    match &state.draft.ostim_dir {
        Some(path) => {
            let valid = library::is_install(std::path::Path::new(path));
            path_label(ui, path, valid);
            if !valid {
                ui.label(RichText::new("OStim.esp is not in this folder.").small());
            }
        }
        None => {
            ui.label(RichText::new("No folder selected.").small().weak());
        }
    }
}
