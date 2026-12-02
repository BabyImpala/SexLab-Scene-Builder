use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::project::{
    fnis_list::{
        anim_objs_to_csv,
        lookup_fnis_objects,
        parse_fnis_event_files,
        parse_fnis_list_file,
        FnisAnimObjects,
    },
    slanim_source::{
        parse_slanim_source_file,
        spaced_anim_objs_to_csv,
        SourceAnim,
    },
};

use super::{crud::Package, types::EnrichSummary};

impl Package {
    /// Enrich package animations from SLAnim source files (sources.txt).
    pub fn enrich_from_slanim_paths(
        &mut self,
        paths: &[PathBuf],
    ) -> Result<EnrichSummary, String> {
        let mut summary = EnrichSummary {
            files: paths.len(),
            ..Default::default()
        };
        let mut source_anims: Vec<SourceAnim> = Vec::new();
        for path in paths {
            let parsed = parse_slanim_source_file(path)?;
            summary.animations_in_source += parsed.len();
            source_anims.extend(parsed);
        }

        for anim in &source_anims {
            let mut matched = false;
            for scene in self.scenes.values_mut() {
                if !scene_matches_source(&*scene, anim) {
                    continue;
                }
                matched = true;
                let updated = apply_source_objects(scene, anim);
                if updated > 0 {
                    summary.scenes_enriched += 1;
                    summary.positions_updated += updated;
                }
            }
            if !matched {
                summary.unmatched_ids.push(anim.id.clone());
            }
        }
        Ok(summary)
    }

    /// Rewrite SLAL event names to the `.hkx` stems they play, via the FNIS lists, else a
    /// unique prefixed match under `pack_dir`. Unresolved events are kept. Returns the count.
    pub fn resolve_events_to_hkx_files(&mut self, fnis_lists: &[PathBuf], pack_dir: &Path) -> usize {
        let mut by_event: HashMap<String, String> = HashMap::new();
        for list in fnis_lists {
            // lists are often not UTF-8
            let Ok(bytes) = std::fs::read(list) else { continue };
            for (event, stem) in parse_fnis_event_files(&String::from_utf8_lossy(&bytes)) {
                by_event.entry(event).or_insert(stem);
            }
        }
        let mut on_disk: Vec<String> = Vec::new();
        collect_hkx_stems(pack_dir, 0, &mut on_disk);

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

    /// Enrich package animations from FNIS AnimList files.
    pub fn enrich_from_fnis_paths(
        &mut self,
        paths: &[PathBuf],
    ) -> Result<EnrichSummary, String> {
        let mut summary = EnrichSummary {
            files: paths.len(),
            ..Default::default()
        };
        let mut merged: HashMap<String, FnisAnimObjects> = HashMap::new();
        for path in paths {
            let parsed = parse_fnis_list_file(path)?;
            for (event, objs) in parsed {
                merged.insert(event, objs);
            }
        }
        summary.animations_in_source = merged.len();

        let mut matched_events: HashSet<String> = HashSet::new();
        for scene in self.scenes.values_mut() {
            let updated = apply_fnis_objects(scene, &merged, &mut matched_events);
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
        Ok(summary)
    }
}

/// Check if a scene matches a SLAnim source entry by name or event ID.
fn scene_matches_source(scene: &crate::project::scene::Scene, anim: &SourceAnim) -> bool {
    if !anim.name.is_empty() {
        if scene.name.eq_ignore_ascii_case(&anim.name) {
            return true;
        }
        // SLAnim name prefixes (e.g. "Billyy ") are applied in JSON display names
        if scene
            .name
            .to_ascii_lowercase()
            .ends_with(&anim.name.to_ascii_lowercase())
        {
            return true;
        }
    }
    let sanitized = super::fnis::sanitize_anim_id(&scene.name, "");
    if !sanitized.is_empty() && sanitized == anim.id {
        return true;
    }
    let prefix = format!("{}_A", anim.id);
    for stage in &scene.stages {
        for pos in &stage.positions {
            if pos
                .event
                .iter()
                .any(|e| e == &anim.id || e.starts_with(&prefix))
            {
                return true;
            }
        }
    }
    false
}

/// Apply animation objects from a SLAnim source to matching positions.
fn apply_source_objects(
    scene: &mut crate::project::scene::Scene,
    anim: &SourceAnim,
) -> usize {
    let mut updated = 0;
    let actor_count = scene
        .stages
        .first()
        .map(|s| s.positions.len())
        .unwrap_or(0);
    for actor_idx in 0..actor_count {
        let src_actor = actor_idx + 1;
        let default_obj = anim.actor_objects.get(&src_actor);
        let stage_map = anim.stage_objects.get(&src_actor);
        for (si, stage) in scene.stages.iter_mut().enumerate() {
            let stage_num = si + 1;
            let obj = stage_map
                .and_then(|m| m.get(&stage_num))
                .or(default_obj);
            let Some(obj) = obj else {
                continue;
            };
            if obj.is_empty() {
                continue;
            }
            let Some(pos) = stage.positions.get_mut(actor_idx) else {
                continue;
            };
            let converted = spaced_anim_objs_to_csv(obj);
            if pos.anim_obj != converted {
                pos.anim_obj = converted;
                updated += 1;
            }
        }
    }
    updated
}

/// Apply AnimObjects from FNIS lists onto matching stage positions (overwrites when found).
fn apply_fnis_objects(
    scene: &mut crate::project::scene::Scene,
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
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for entry in rd.flatten() {
        let path = entry.path();
        let Ok(ft) = entry.file_type() else { continue };
        if ft.is_dir() {
            collect_hkx_stems(&path, depth + 1, out);
        } else if path.extension().map_or(false, |e| e.eq_ignore_ascii_case("hkx")) {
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
