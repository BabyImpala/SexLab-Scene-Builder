//! Ids derived from pack content, so that converting a SLAL pack again gives the same ids.

#[cfg(test)]
#[path = "../../../tests/unit/project/slr/predictable_ids.rs"]
mod tests;

use std::collections::{HashMap, HashSet};

use crate::definitions::{NanoID, Node};
use crate::project::package::Package;

impl Package {
    /// Replaces the random pack, scene and stage ids with predictable ones. Each is built from:
    /// * `prefix_hash`: the AnimDirName, or the pack name if that is empty
    /// * `scene.id`: `prefix_hash` + `scene.name`
    /// * `stage.id`: `scene.id` and `stage.stage_id()`
    /// Names and stage ids are compared without case or surrounding whitespace.
    /// Repeats of the same input get distinct ids in the order they appear.
    pub(crate) fn apply_predictable_ids(&mut self) {
        let anim_dir = self.anim_dir_name.trim();
        let pack = if anim_dir.is_empty() {
            self.pack_name.trim()
        } else {
            anim_dir
        }
        .to_ascii_lowercase();
        self.prefix_hash = NanoID::derived_prefix(&[&pack]);

        let mut scene_ids = HashSet::new();
        let mut stage_ids = HashSet::new();
        for (_, mut scene) in std::mem::take(&mut self.scenes) {
            let name = scene.name.trim().to_ascii_lowercase();
            scene.id = unused_id(&mut scene_ids, &["scene", &self.prefix_hash.0, &name]);

            let mut renamed: HashMap<NanoID, NanoID> = HashMap::new();
            for stage in &mut scene.stages {
                let key = stage.stage_id().trim().to_ascii_lowercase();
                let id = unused_id(&mut stage_ids, &["stage", &scene.id.0, &key]);
                renamed.insert(std::mem::replace(&mut stage.id, id.clone()), id);
            }

            let rename = |id: NanoID| renamed.get(&id).cloned().unwrap_or(id);
            scene.root = rename(std::mem::take(&mut scene.root));
            scene.graph = std::mem::take(&mut scene.graph)
                .into_iter()
                .map(|(id, mut node): (NanoID, Node)| {
                    node.dest = node.dest.into_iter().map(rename).collect();
                    (rename(id), node)
                })
                .collect();

            self.scenes.insert(scene.id.clone(), scene);
        }
    }
}

/// Returns the id derived from `parts` and records it in `used`. If that id is already in `used`,
/// the counter 0, 1, 2, ... is appended to `parts` until the id is new. Identical inputs still get
/// distinct ids, in the order they appear.
fn unused_id(used: &mut HashSet<NanoID>, parts: &[&str]) -> NanoID {
    let mut repeat = 0u32;
    loop {
        let counter = repeat.to_string();
        let mut seed = parts.to_vec();
        seed.push(&counter);
        let id = NanoID::derived_nanoid(&seed);
        if used.insert(id.clone()) {
            return id;
        }
        repeat += 1;
    }
}
