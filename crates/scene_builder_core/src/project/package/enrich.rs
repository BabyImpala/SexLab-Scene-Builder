use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use crate::project::{
    fnis_list::{
        anim_objs_to_csv,
        lookup_fnis_objects,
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
