//! Output paths and OStim ids for a pack export.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::definitions::NanoID;
use crate::project::fnis::write::sanitize_anim_id;
use crate::project::ostim::events::ostim_id;
use crate::project::package::Package;
use crate::project::package::scene::Scene;
use crate::project::package::scene::stage::Stage;

const SCENES_DIR: [&str; 4] = ["SKSE", "Plugins", "OStim", "scenes"];

pub fn scenes_root(pack_root: &Path) -> PathBuf {
    SCENES_DIR
        .iter()
        .fold(pack_root.to_path_buf(), |path, part| path.join(part))
}

/// The source folder when the scene was imported, else a name made from the scene name.
pub fn scene_folder(scene: &Scene) -> String {
    scene
        .ostim
        .get("folder")
        .and_then(Value::as_str)
        .filter(|folder| !folder.is_empty())
        .map_or_else(|| ostim_id(&scene.name, &scene.id.0), str::to_string)
}

pub fn stored_id(stage: &Stage) -> Option<&str> {
    stage
        .ostim
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
}

/// OStim id of every stage, unique ignoring case. A repeated stored id gets `_2`, `_3`, ...
pub fn node_ids(package: &Package) -> HashMap<NanoID, String> {
    let prefix = sanitize_anim_id(&package.fnis_mod_name(), &package.prefix_hash.0);
    let stages = || {
        package
            .scenes
            .values()
            .flat_map(|scene| scene.stages.iter().map(move |stage| (scene, stage)))
    };
    let mut taken: HashSet<String> = stages()
        .filter_map(|(_, stage)| stored_id(stage))
        .map(str::to_ascii_lowercase)
        .collect();

    let mut kept = HashSet::new();
    let mut ids = HashMap::new();
    for (scene, stage) in stages() {
        let id = match stored_id(stage) {
            Some(id) if kept.insert(id.to_ascii_lowercase()) => id.to_string(),
            Some(id) => unique(&mut taken, id.to_string()),
            None => {
                let name = format!("{prefix}_{}_{}", scene.name, stage.name);
                unique(&mut taken, ostim_id(&name, &stage.id.0))
            }
        };
        ids.insert(stage.id.clone(), id);
    }
    ids
}

impl Package {
    /// Renames repeated Stage IDs, along with the events derived from them.
    pub(crate) fn dedupe_stage_ids(&mut self) {
        let mut taken: HashSet<String> = self
            .scenes
            .values()
            .flat_map(|scene| &scene.stages)
            .filter_map(stored_id)
            .map(str::to_ascii_lowercase)
            .collect();
        let mut kept = HashSet::new();
        for scene in self.scenes.values_mut() {
            for stage in &mut scene.stages {
                let Some(id) = stored_id(stage).map(str::to_string) else {
                    continue;
                };
                if !kept.insert(id.to_ascii_lowercase()) {
                    let new_id = unique(&mut taken, id);
                    stage.set_stage_id(&new_id);
                }
            }
        }
    }
}

fn unique(taken: &mut HashSet<String>, base: String) -> String {
    let mut id = base.clone();
    let mut count = 1;
    while !taken.insert(id.to_ascii_lowercase()) {
        count += 1;
        id = format!("{base}_{count}");
    }
    id
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/export/layout.rs"]
mod tests;
