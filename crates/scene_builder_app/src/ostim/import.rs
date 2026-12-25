//! OStim pack import, run on a worker thread.

use std::path::PathBuf;
use std::thread;

use scene_builder_core::{Progress, project};

use crate::app::state::SceneBuilderApp;
use crate::config::constants;
use crate::ostim::state::OstimPacks;
use crate::widgets::progress_track::{ChannelProgress, JobEvent, JobUi};

impl SceneBuilderApp {
    pub(crate) fn start_ostim_import(&mut self, path: PathBuf) {
        self.add_hkx_root(path.clone());
        let tx = self.job_tx.clone();
        self.job = JobUi {
            active: true,
            title: "Import OStim".into(),
            message: "Finding scenes…".into(),
            fraction: constants::PROGRESS_IMPORT_INITIAL,
        };
        thread::spawn(move || {
            let progress = ChannelProgress::new(tx.clone());
            progress.set_title("Import OStim");
            let dirs = match project::ostim::import::discover::pack_dirs(&path) {
                Ok(dirs) => dirs,
                Err(e) => {
                    let _ = tx.send(JobEvent::Finished {
                        ok: false,
                        message: e.to_string(),
                    });
                    return;
                }
            };
            // Folders that share an AnimDir Name become one candidate, imported as one package.
            let candidates = match project::ostim::import::discover::group_by_anim_dir(dirs) {
                Ok(groups) => groups,
                Err(e) => {
                    let _ = tx.send(JobEvent::Finished {
                        ok: false,
                        message: e.to_string(),
                    });
                    return;
                }
            };
            let _ = tx.send(ostim_import_event(&progress, candidates, 0));
        });
    }

    /// Re-import a different pack from the already-scanned packs.
    pub(crate) fn switch_ostim_candidate(&mut self, idx: usize) {
        if idx >= self.ostim.packs.candidates.len() {
            return;
        }
        let candidates = self.ostim.packs.candidates.clone();
        let tx = self.job_tx.clone();
        self.job = JobUi {
            active: true,
            title: "Import OStim".into(),
            message: "Finding scenes…".into(),
            fraction: constants::PROGRESS_IMPORT_INITIAL,
        };
        thread::spawn(move || {
            let progress = ChannelProgress::new(tx.clone());
            progress.set_title("Import OStim");
            let _ = tx.send(ostim_import_event(&progress, candidates, idx));
        });
    }
}

fn ostim_import_event(
    progress: &ChannelProgress,
    candidates: Vec<(Vec<PathBuf>, String)>,
    idx: usize,
) -> JobEvent {
    match project::ostim::import::import_ostim_packs(&candidates[idx].0, Some(progress)) {
        Ok(imported) => {
            for warning in &imported.warnings {
                log::warn!("{warning}");
            }
            JobEvent::PackageUpdated {
                message: format!(
                    "Imported {} scene(s) from OStim pack, {} warning(s)",
                    imported.package.scenes.len(),
                    imported.warnings.len()
                ),
                package: imported.package,
                dirty: false,
                slal_candidates: Vec::new(),
                slal_candidate_idx: 0,
                ostim_packs: OstimPacks {
                    candidates,
                    current: idx,
                },
            }
        }
        Err(message) => JobEvent::Finished { ok: false, message },
    }
}
