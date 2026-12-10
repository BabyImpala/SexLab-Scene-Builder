use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use super::super::project::Package;
use crate::package::project::scene::Scene;
use serde::{Deserialize, Serialize};

use super::super::fnis::parse::{
    anim_objs_to_csv, lookup_fnis_objects, parse_fnis_event_files, parse_fnis_footik_keys,
    parse_fnis_list_file, FnisAnimObjects,
};

/// Result summary of an enrich pass (from FNIS lists).
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct EnrichSummary {
    pub files: usize,
    pub animations_in_source: usize,
    pub scenes_enriched: usize,
    pub positions_updated: usize,
    pub unmatched_ids: Vec<String>,
}

impl EnrichSummary {
    pub fn message_fnis(&self) -> String {
        let mut msg = format!(
            "AnimList files: {}\nEvents with AnimObjects: {}\nScenes enriched: {}\nPositions updated: {}",
            self.files,
            self.animations_in_source,
            self.scenes_enriched,
            self.positions_updated
        );
        if !self.unmatched_ids.is_empty() {
            let preview: Vec<_> = self.unmatched_ids.iter().take(12).cloned().collect();
            msg.push_str(&format!(
                "\nUnmatched ({}): {}",
                self.unmatched_ids.len(),
                preview.join(", ")
            ));
            if self.unmatched_ids.len() > 12 {
                msg.push_str(", …");
            }
        }
        msg
    }
}

impl Package {
    /// Rewrite SLAL event names to the `.hkx` stems they play, via the FNIS lists, else a
    /// unique prefixed match under `pack_dir`. Unresolved events are kept. Returns the count.
    pub fn resolve_events_to_hkx_files(
        &mut self,
        fnis_lists: &[PathBuf],
        pack_dir: &Path,
    ) -> usize {
        self.resolve_events_to_hkx_files_opt(fnis_lists, Some(pack_dir))
    }

    /// Same as [`Self::resolve_events_to_hkx_files`], but only scans disk for `.hkx` stems
    /// when `pack_dir` is `Some`.
    pub(crate) fn resolve_events_to_hkx_files_opt(
        &mut self,
        fnis_lists: &[PathBuf],
        pack_dir: Option<&Path>,
    ) -> usize {
        let mut by_event: HashMap<String, String> = HashMap::new();
        for list in fnis_lists {
            // lists are often not UTF-8
            let Ok(bytes) = std::fs::read(list) else {
                continue;
            };
            for (event, stem) in parse_fnis_event_files(&String::from_utf8_lossy(&bytes)) {
                by_event.entry(event).or_insert(stem);
            }
        }
        let mut on_disk: Vec<String> = Vec::new();
        if let Some(dir) = pack_dir {
            collect_hkx_stems(dir, 0, &mut on_disk);
        }

        let mut rewritten = 0;
        for scene in self.scenes.values_mut() {
            for stage in &mut scene.stages {
                let auto_name = stage.name_from_first_hkx();
                let mut changed = false;
                for pos in &mut stage.positions {
                    for ev in &mut pos.event {
                        let key = ev.trim().to_ascii_lowercase();
                        if key.is_empty() {
                            continue;
                        }
                        let stem = by_event
                            .get(&key)
                            .cloned()
                            .or_else(|| unique_prefixed_match(&key, &on_disk));
                        if let Some(stem) = stem {
                            if *ev != stem {
                                *ev = stem;
                                rewritten += 1;
                                changed = true;
                            }
                        }
                    }
                }
                // keep auto-derived stage names in step
                if changed && stage.name == auto_name {
                    let name = stage.name_from_first_hkx();
                    if !name.is_empty() {
                        stage.name = name;
                    }
                }
            }
        }
        rewritten
    }

    /// Infer the pack's on-disk `AnimDirName` (`.../animations/<AnimDirName>/FNIS_*_List.txt`)
    /// by finding which FNIS AnimList folder matches the most stage events in this package.
    /// Useful in multi-pack mods (e.g. Anubs) where several `SLAnims/json/*.json` files share
    /// one mod root and `SLAnims/source/` may be absent.
    pub(crate) fn resolve_anim_dir_from_fnis_lists(
        &self,
        fnis_lists: &[PathBuf],
    ) -> Option<String> {
        let mut pack_events: HashSet<String> = HashSet::new();
        for scene in self.scenes.values() {
            for stage in &scene.stages {
                for pos in &stage.positions {
                    let ev = pos.event_name.trim();
                    if !ev.is_empty() {
                        pack_events.insert(ev.to_ascii_lowercase());
                    }
                    for e in &pos.event {
                        let e = e.trim();
                        if !e.is_empty() {
                            pack_events.insert(e.to_ascii_lowercase());
                        }
                    }
                }
            }
        }
        if pack_events.is_empty() {
            return None;
        }

        // Accumulate match counts per AnimDirName (a single pack can have both human and
        // creature lists under separate races sharing the same `<AnimDirName>`).
        let mut counts: HashMap<String, (String, usize)> = HashMap::new();
        for list in fnis_lists {
            let Some(anim_dir) = anim_dir_from_fnis_list_path(list) else {
                continue;
            };
            let Ok(bytes) = std::fs::read(list) else {
                continue;
            };
            let mut list_events: HashSet<String> = HashSet::new();
            for (ev, _) in parse_fnis_event_files(&String::from_utf8_lossy(&bytes)) {
                list_events.insert(ev);
            }
            let hits = pack_events
                .iter()
                .filter(|ev| {
                    list_events.contains(ev.as_str())
                        || (ev.len() > 4 && list_events.contains(&ev[4..]))
                })
                .count();
            if hits > 0 {
                let key = anim_dir.to_ascii_lowercase();
                counts
                    .entry(key)
                    .and_modify(|(_, c)| *c += hits)
                    .or_insert((anim_dir, hits));
            }
        }

        counts
            .into_values()
            .max_by(|(a_name, a_cnt), (b_name, b_cnt)| {
                a_cnt.cmp(b_cnt).then_with(|| b_name.cmp(a_name))
            })
            .map(|(name, _)| name)
    }

    /// Enrich package animations from FNIS AnimList files.
    pub fn enrich_from_fnis_animlists(
        &mut self,
        paths: &[PathBuf],
    ) -> Result<EnrichSummary, String> {
        let mut summary = EnrichSummary {
            files: paths.len(),
            ..Default::default()
        };
        let mut merged: HashMap<String, FnisAnimObjects> = HashMap::new();
        let mut footik: HashMap<String, FnisAnimObjects> = HashMap::new();
        for path in paths {
            // lists are often not UTF-8
            if let Ok(bytes) = std::fs::read(path) {
                for key in parse_fnis_footik_keys(&String::from_utf8_lossy(&bytes)) {
                    footik.insert(key, FnisAnimObjects::default());
                }
            }
            let parsed = parse_fnis_list_file(path)?;
            for (event, objs) in parsed {
                merged.insert(event, objs);
            }
        }
        summary.animations_in_source = merged.len();

        let mut matched_events: HashSet<String> = HashSet::new();
        for scene in self.scenes.values_mut() {
            let updated = apply_fnis_animlist_objects(scene, &merged, &mut matched_events);
            if updated > 0 {
                summary.scenes_enriched += 1;
                summary.positions_updated += updated;
            }
        }
        for event in merged.keys() {
            if !matched_events.contains(event) {
                summary.unmatched_ids.push(event.clone());
            }
        }
        summary.unmatched_ids.sort();

        if !footik.is_empty() {
            for scene in self.scenes.values_mut() {
                for stage in &mut scene.stages {
                    for pos in &mut stage.positions {
                        let Some(event) = pos.event.first().filter(|e| !e.is_empty()) else {
                            continue;
                        };
                        if lookup_fnis_objects(&footik, event).is_some() {
                            pos.foot_ik_disable = true;
                        }
                    }
                }
            }
        }
        Ok(summary)
    }
}

/// Extract `<AnimDirName>` when `list_path` sits at `.../animations/<AnimDirName>/FNIS_*_List.txt`.
fn anim_dir_from_fnis_list_path(list_path: &Path) -> Option<String> {
    let anim_dir = list_path.parent()?;
    let animations_dir = anim_dir.parent()?;
    let is_animations = animations_dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("animations"));
    if !is_animations {
        return None;
    }
    anim_dir.file_name()?.to_str().map(str::to_string)
}

/// Apply AnimObjects from FNIS lists onto matching stage positions (overwrites when found).
fn apply_fnis_animlist_objects(
    scene: &mut Scene,
    map: &HashMap<String, FnisAnimObjects>,
    matched_events: &mut HashSet<String>,
) -> usize {
    let mut updated = 0;
    for stage in &mut scene.stages {
        for pos in &mut stage.positions {
            let Some(event) = pos.event.first().filter(|e| !e.is_empty()) else {
                continue;
            };
            let Some((map_key, objs)) = lookup_fnis_objects(map, event) else {
                continue;
            };
            matched_events.insert(map_key.to_string());
            let converted = anim_objs_to_csv(&objs.anim_objs);
            if converted.is_empty() {
                continue;
            }
            if pos.anim_obj != converted {
                pos.anim_obj = converted;
                updated += 1;
            }
        }
    }
    updated
}

fn collect_hkx_stems(dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 10 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            collect_hkx_stems(&path, depth + 1, out);
        } else if path
            .extension()
            .map_or(false, |e| e.eq_ignore_ascii_case("hkx"))
        {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                out.push(stem.to_string());
            }
        }
    }
}

/// The single stem equal to `event` minus a leading `<prefix>_`.
fn unique_prefixed_match(event_lower: &str, stems: &[String]) -> Option<String> {
    let mut hits = stems.iter().filter(|s| {
        let s = s.to_ascii_lowercase();
        event_lower.len() > s.len()
            && event_lower.ends_with(&s)
            && event_lower.as_bytes()[event_lower.len() - s.len() - 1] == b'_'
    });
    match (hits.next(), hits.next()) {
        (Some(s), None) => Some(s.clone()),
        _ => None,
    }
}
