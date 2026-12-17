//! Re-converting a SLAL pack over an earlier conversion of it, like `slsb-convert.py --update`.
//!
//! Every import makes new ids. SexLab P+ saves a player's scene settings per pack in
//! `<pack>_<prefix hash>.yaml`, keyed by scene id (enabled) and stage id (offsets), so a
//! conversion with new ids drops them. Taking the earlier conversion's ids keeps them.

#[cfg(test)]
#[path = "../../../tests/unit/project/slal/update.rs"]
mod tests;

use std::collections::{HashMap, HashSet};

use crate::definitions::NanoID;
use crate::project::package::Package;
use crate::project::package::scene::Scene;
use crate::project::package::scene::stage::Stage;

/// How many ids [`Package::keep_ids_from`] took.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct KeptIds {
    pub scenes: usize,
    pub stages: usize,
}

/// The names a stage's first animation goes by: its event (the `.hkx` stem since 3.1.2) and
/// its SLAL id (`event_name`; older conversions use it as the event).
fn animation_names(stage: &Stage) -> HashSet<String> {
    let Some(position) = stage.positions.first() else {
        return HashSet::new();
    };
    position
        .event
        .first()
        .into_iter()
        .chain(std::iter::once(&position.slal_opts.event_name))
        .filter(|name| !name.is_empty())
        .map(|name| name.to_lowercase())
        .collect()
}

fn same_animation(a: &Stage, b: &Stage) -> bool {
    !animation_names(a).is_disjoint(&animation_names(b))
}

fn same_scene(new: &Scene, old: &Scene) -> bool {
    new.name == old.name
        && match (new.stages.first(), old.stages.first()) {
            (Some(a), Some(b)) => same_animation(a, b),
            _ => false,
        }
}

/// Give `scene`'s stages the ids of `old`'s, in order, when both have the same number of
/// stages and every stage starts on the same animation. Returns the number of stages.
fn keep_stage_ids(scene: &mut Scene, old: &Scene) -> usize {
    if scene.stages.len() != old.stages.len()
        || !scene
            .stages
            .iter()
            .zip(&old.stages)
            .all(|(a, b)| same_animation(a, b))
    {
        return 0;
    }
    let ids: HashMap<NanoID, NanoID> = scene
        .stages
        .iter()
        .zip(&old.stages)
        .map(|(new, old)| (new.id.clone(), old.id.clone()))
        .collect();
    let map = |id: &NanoID| ids.get(id).cloned().unwrap_or_else(|| id.clone());
    for stage in &mut scene.stages {
        stage.id = map(&stage.id);
    }
    scene.root = map(&scene.root);
    scene.graph = std::mem::take(&mut scene.graph)
        .into_iter()
        .map(|(id, mut node)| {
            node.dest = node.dest.iter().map(map).collect();
            (map(&id), node)
        })
        .collect();
    scene.stages.len()
}

impl Package {
    /// Take the pack hash, scene ids and stage ids of `previous`, an earlier conversion of
    /// the same pack, and its author when this one has none.
    ///
    /// A scene takes the id of the scene in `previous` with the same name that starts on the
    /// same animation, each earlier id at most once; see [`keep_stage_ids`] for its stages.
    pub fn keep_ids_from(&mut self, previous: &Package) -> KeptIds {
        self.prefix_hash = previous.prefix_hash.clone();
        if self.pack_author.trim().is_empty() {
            self.pack_author = previous.pack_author.clone();
        }
        let mut kept = KeptIds::default();
        let mut taken: HashSet<&NanoID> = HashSet::new();
        for (_, mut scene) in std::mem::take(&mut self.scenes) {
            let old = previous
                .scenes
                .values()
                .find(|old| !taken.contains(&old.id) && same_scene(&scene, old));
            if let Some(old) = old {
                taken.insert(&old.id);
                scene.id = old.id.clone();
                kept.scenes += 1;
                kept.stages += keep_stage_ids(&mut scene, old);
            }
            self.scenes.insert(scene.id.clone(), scene);
        }
        kept
    }
}
