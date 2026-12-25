//! OStim side of exporting.

use std::path::{Path, PathBuf};

use egui::Context;
use scene_builder_core::definitions::NanoID;
use scene_builder_core::project::package::Package;
use scene_builder_core::project::{self};

use crate::app::state::SceneBuilderApp;
use crate::config::prefs::ExportScope;

/// What an export of several imported OStim packs writes.
pub(crate) struct OstimBatch {
    /// Output folder of the loaded pack.
    pub(crate) current_folder: Option<String>,
    /// Folders and name of every other pack.
    pub(crate) others: Vec<(Vec<PathBuf>, String)>,
}

impl SceneBuilderApp {
    /// Whether this export covers several imported OStim packs.
    fn export_scope_has_ostim_packs(&self) -> bool {
        self.prefs.export_scope != ExportScope::Selected && self.ostim.packs.candidates.len() > 1
    }

    /// Several OStim packs can share an AnimDir Name, so each is named after its source folder.
    pub(crate) fn ostim_export_batch(&self) -> Option<OstimBatch> {
        if !self.export_scope_has_ostim_packs() {
            return None;
        }
        let packs = &self.ostim.packs;
        Some(OstimBatch {
            current_folder: packs.candidates.get(packs.current).map(|(_, name)| name.clone()),
            others: packs
                .candidates
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != packs.current)
                .map(|(_, c)| c.clone())
                .collect(),
        })
    }

    /// The folders a batch export writes under `parent`, or `None` for any other export.
    pub(crate) fn ostim_write_roots(&self, parent: &Path) -> Option<Vec<PathBuf>> {
        self.export_scope_has_ostim_packs().then(|| {
            self.ostim
                .packs
                .candidates
                .iter()
                .map(|(_, name)| parent.join(name))
                .collect()
        })
    }

    /// False when `kind` writes OStim files and the install folder is missing.
    pub(crate) fn ostim_export_ready(&mut self, ctx: &Context, kind: project::ExportKind) -> bool {
        let ostim = matches!(kind, project::ExportKind::OStim | project::ExportKind::All);
        !ostim || self.require_ostim_dir(ctx)
    }

    /// OStim's own animations fill the events that imported packs do not ship with their .hkx.
    pub(crate) fn add_ostim_hkx_root(&mut self) {
        if self.prefs.include_hkx {
            if let Some(dir) = self.prefs.ostim_dir.clone() {
                self.add_hkx_root(PathBuf::from(dir));
            }
        }
    }

    pub(crate) fn request_ostim_json(&mut self, ctx: &Context, scene_id: NanoID) {
        if self.require_ostim_dir(ctx) {
            self.spawn_ostim_json_dialog(scene_id);
        }
    }

    pub(crate) fn write_ostim_scene(&mut self, path: &Path, scene_id: NanoID) {
        let result = self.package.write_ostim_json(
            path,
            std::slice::from_ref(&scene_id),
            &self.ostim.library.expressions,
        );
        self.status = match result {
            Ok(count) => format!("Wrote {count} OStim node file(s)"),
            Err(error) => format!("OStim JSON export failed: {error}"),
        };
    }

    pub(crate) fn apply_ostim_dir(&mut self, ctx: &Context, path: PathBuf) {
        if let Some(bridge) = &self.prefs_bridge {
            if let Ok(mut b) = bridge.lock() {
                b.editor.draft.ostim_dir = Some(path.to_string_lossy().into_owned());
            }
        }
        if let Some(vp) = self.prefs_viewport_id {
            ctx.request_repaint_of(vp);
        }
    }
}

/// An add-on imported on its own keeps its folder name inside the output. With one output per
/// pack, or one shared output, its scenes go straight under `SKSE`.
pub(crate) fn drop_option_folders(pack: &mut Package) {
    for scene in pack.scenes.values_mut() {
        scene.ostim.remove("option");
    }
}

pub(crate) fn load_ostim_candidate(paths: &[PathBuf]) -> Result<Package, String> {
    let mut pack = project::ostim::import::import_ostim_packs(paths, None)?.package;
    drop_option_folders(&mut pack);
    Ok(pack)
}
