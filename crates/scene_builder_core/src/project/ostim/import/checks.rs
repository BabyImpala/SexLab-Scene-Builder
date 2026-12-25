//! Checks on a freshly imported pack: events with no `.hkx` are marked external, menu scenes are
//! flagged OStim-only, and what OStim silently ignores is reported.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::project::ostim::nav::{Direction, StageNav};
use crate::project::package::Package;
use crate::project::package::scene::Scene;

impl Scene {
    /// A menu or hub scene: used by OStim only, and left out of the `.slr`.
    pub fn is_ostim_only(&self) -> bool {
        self.ostim.get("ostim_only").and_then(Value::as_bool) == Some(true)
    }
}

/// Scenes with fewer stages than this are used by OStim only and left out of the `.slr`.
pub const MIN_SLR_STAGES: usize = 6;

pub fn run(package: &mut Package, pack: &Path, warnings: &mut Vec<String>) {
    // With no .hkx at all there is nothing to compare against (scene-only add-ons).
    let clips = hkx_stems(pack);
    let mut menus = 0;
    for scene in package.scenes.values_mut() {
        for stage in &mut scene.stages {
            let name = stage.name.clone();

            let speeds = stage.ostim.get("speeds").and_then(Value::as_array);
            let count = speeds.map_or(0, Vec::len) as i64;
            if let Some(speed) = stage.ostim.get("defaultSpeed").and_then(Value::as_i64) {
                if speed < 0 || speed >= count {
                    warnings.push(format!(
                        "{name}: defaultSpeed {speed} is outside its {count} speeds"
                    ));
                }
            }

            if let Ok(nav) = StageNav::read(&stage.ostim) {
                let doubled = nav.nav.values().any(|link| link.buttons.len() > 1);
                let out: Vec<_> =
                    nav.links.iter().filter(|l| l.direction == Direction::Out).collect();
                let doubled_link = out
                    .iter()
                    .enumerate()
                    .any(|(i, l)| out[..i].iter().any(|other| other.end == l.end));
                if doubled || doubled_link {
                    warnings.push(format!(
                        "{name}: two navigations lead to one destination, OStim keeps the first"
                    ));
                }
            }

            let events: Vec<&String> = stage.positions.iter().flat_map(|p| &p.event).collect();
            if !clips.is_empty()
                && !events.is_empty()
                && !events.iter().any(|e| clips.contains(&e.to_ascii_lowercase()))
            {
                warnings.push(format!(
                    "{name}: no animation file matches its events ({}), so the stage is \
                     external and gets no AnimList",
                    events.iter().map(|e| e.as_str()).collect::<Vec<_>>().join(", ")
                ));
                stage.ostim.insert("external".into(), true.into());
            }
        }

        let menu = !scene.stages.is_empty()
            && scene
                .stages
                .iter()
                .all(|s| s.ostim.get("external").and_then(Value::as_bool) == Some(true));
        let small = !scene.stages.is_empty() && scene.stages.len() < MIN_SLR_STAGES;
        if menu {
            scene.private = true;
        }
        if menu || small {
            scene.ostim.insert("ostim_only".into(), true.into());
            menus += 1;
        }
    }
    if menus > 0 {
        warnings.push(format!(
            "{menus} scene(s) are OStim-only and left out of the .slr (no animations of their own, or fewer than {MIN_SLR_STAGES} stages)"
        ));
    }
}

/// Lowercased stems of every `.hkx` under `dir`.
fn hkx_stems(dir: &Path) -> HashSet<String> {
    let mut stems = HashSet::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("hkx")) {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    stems.insert(stem.to_ascii_lowercase());
                }
            }
        }
    }
    stems
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/import/checks.rs"]
mod tests;
