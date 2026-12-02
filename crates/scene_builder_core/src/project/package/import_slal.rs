use std::{
    fs,
    io::BufReader,
    path::PathBuf,
};

use crate::{
    project::{
        define::{Node, Sex},
        position::Position,
    },
    racekeys::map_legacy_to_racekey,
    Progress,
};

use super::super::NanoID;
use super::super::scene::Scene;
use super::super::stage::Stage;
use super::super::tags::{canonical_tag, contains_tag};
use super::crud::Package;
use super::types::MS_PER_SECOND;

impl Package {
    /// Import a SLAL pack folder: locate JSON, then auto-enrich FNIS lists and sources.txt.
    pub fn from_slal_pack(
        dir: PathBuf,
        progress: Option<&dyn Progress>,
    ) -> Result<Package, String> {
        if !dir.is_dir() {
            return Err(format!(
                "SLAL pack path is not a folder: {}",
                dir.display()
            ));
        }
        if let Some(p) = progress {
            p.set_message("Reading SLAL JSON…");
        }
        let json_path = super::slal_io::find_slal_json(&dir)?;
        let mut prjct = Package::from_slal(json_path.clone())?;

        let mut fnis_lists = Vec::new();
        let mut source_files = Vec::new();
        if let Some(p) = progress {
            p.set_message("Scanning FNIS lists and sources…");
            p.set_fraction(0.25);
        }
        super::slal_io::collect_slal_enrich_files(&dir, &mut fnis_lists, &mut source_files)?;

        if !fnis_lists.is_empty() {
            if let Some(p) = progress {
                p.set_message("Enriching from FNIS lists…");
                p.set_fraction(0.5);
            }
            let summary = prjct.enrich_from_fnis_paths(&fnis_lists)?;
            log::info!(
                "FNIS enrich: {} list(s), {} event(s), {} position(s) updated, {} unmatched",
                summary.files,
                summary.animations_in_source,
                summary.positions_updated,
                summary.unmatched_ids.len()
            );
        }

        // after the FNIS enrich, which matches by event name
        let resolved = prjct.resolve_events_to_hkx_files(&fnis_lists, &dir);
        log::info!("Resolved {} event(s) to their .hkx file names", resolved);

        if !source_files.is_empty() {
            if let Some(p) = progress {
                p.set_message("Enriching from SLAnim sources…");
                p.set_fraction(0.75);
            }
            let summary = prjct.enrich_from_slanim_paths(&source_files)?;
            log::info!(
                "SLAnim sources enrich: {} file(s), {} anim(s), {} scene(s) enriched, {} unmatched",
                summary.files,
                summary.animations_in_source,
                summary.scenes_enriched,
                summary.unmatched_ids.len()
            );
        }

        if let Some(p) = progress {
            p.set_fraction(1.0);
            p.set_message("Done");
        }
        log::info!(
            "SLAL pack import: JSON {}, FNIS lists {}, sources {} under {}",
            json_path.display(),
            fnis_lists.len(),
            source_files.len(),
            dir.display()
        );
        Ok(prjct)
    }

    /// Parse a SLAL JSON file into a Package.
    pub fn from_slal(path: PathBuf) -> Result<Package, String> {
        let file = fs::File::open(&path).map_err(|e| e.to_string())?;

        let slal: serde_json::Value =
            serde_json::from_reader(BufReader::new(file)).map_err(|e| e.to_string())?;

        let mut prjct = Package::new();
        prjct.version = 0; // SLAL files are always version 0
        // Convert script sets SLAL "name" to the FNIS anim dir (e.g. BPAnims).
        prjct.pack_name = slal["name"]
            .as_str()
            .ok_or("Missing name attribute")?
            .into();

        let anims = slal["animations"]
            .as_array()
            .ok_or("Missing animations attribute")?;
        for animation in anims {
            let mut scene = Scene::default();
            scene.name = animation["name"]
                .as_str()
                .ok_or("Missing name attribute")?
                .into();
            let crt_race = animation["creature_race"].as_str().unwrap_or_default();
            let actors = animation["actors"]
                .as_array()
                .ok_or("Missing actors attribute")?;

            // initialize stages and copy information for every position into the respective stage
            for (n, position) in actors.iter().enumerate() {
                let sex = position["type"].as_str().unwrap_or("male").to_lowercase();
                let events = position["stages"]
                    .as_array()
                    .ok_or("Missing stages attribute")?;
                let actor_add_cum = position
                    .get("add_cum")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0) as i32;

                if scene.stages.is_empty() {
                    for _ in 0..events.len() {
                        scene.stages.push(Stage::new(&scene));
                    }
                    if scene.stages.is_empty() {
                        return Err("Scene has no stages".into());
                    }
                    for stage in &mut scene.stages {
                        stage.positions = vec![Position::new(None); actors.len()];
                    }
                }
                for (i, evt) in events.iter().enumerate() {
                    let edit_position = &mut scene.stages[i].positions[n];
                    let id: String = evt["id"].as_str().ok_or("Missing id attribute")?.into();
                    // `event` is repointed at the real .hkx later on pack import
                    edit_position.event_name = id.clone();
                    edit_position.event = vec![id];
                    edit_position.add_cum = actor_add_cum;
                    // SLAL stage offsets (Skyrim: X=side, Y=forward, Z=up)
                    if let Some(v) = evt.get("side").and_then(|v| v.as_f64()) {
                        edit_position.offset.x = v as f32;
                    }
                    if let Some(v) = evt.get("forward").and_then(|v| v.as_f64()) {
                        edit_position.offset.y = v as f32;
                    }
                    if let Some(v) = evt.get("up").and_then(|v| v.as_f64()) {
                        edit_position.offset.z = v as f32;
                    }
                    if let Some(v) = evt.get("rotate").and_then(|v| v.as_f64()) {
                        edit_position.offset.r = v as f32;
                    }
                    if evt.get("open_mouth").and_then(|v| v.as_bool()) == Some(true) {
                        edit_position.open_mouth = true;
                    }
                    if evt.get("silent").and_then(|v| v.as_bool()) == Some(true) {
                        edit_position.silent = true;
                    }
                    if let Some(sos) = evt.get("sos").and_then(|v| v.as_i64()) {
                        // Persist in project JSON (not .slr); mirrors convert tracking
                        edit_position.schlong = sos.clamp(i8::MIN as i64, i8::MAX as i64) as i8;
                    }
                    // strap_on may be bool or string in the wild
                    if evt.get("strap_on").and_then(|v| v.as_bool()) == Some(true)
                        || evt.get("strap_on").and_then(|v| v.as_str()) == Some("True")
                        || evt.get("strap_on").and_then(|v| v.as_str()) == Some("true")
                    {
                        edit_position.strap_on = true;
                    }
                    match sex.as_str() {
                        "male" | "type" => {
                            edit_position.sex = Sex::male();
                            edit_position.race = "Human".into();
                        }
                        "female" => {
                            edit_position.sex = Sex::female();
                            edit_position.race = "Human".into();
                        }
                        "creaturemale" => {
                            edit_position.sex = Sex::male();
                            edit_position.race = map_legacy_to_racekey(
                                position["race"].as_str().unwrap_or(crt_race),
                            )?;
                        }
                        "creaturefemale" => {
                            edit_position.sex = Sex::female();
                            edit_position.race = map_legacy_to_racekey(
                                position["race"].as_str().unwrap_or(crt_race),
                            )?;
                        }
                        _ => {
                            return Err(format!("Unrecognized gender: {}", sex));
                        }
                    }
                }
                // NOTE: SLAL has no "futa" gender. Earlier versions inferred `sex.futa = true`
                // for any actor slot that ever had `strap_on` set, which incorrectly tagged
                // plain strap-on-toy usage (including on female/creature actors) as futa.
                // `strap_on` is preserved as its own field on each position (see above);
                // it is intentionally no longer used to override `sex` on import. Futa is
                // still a selectable sex in the editor and is only ever set explicitly by
                // the user, or reconstructed on SLAL *export* from an explicit futa position
                // (see `slal_actor_type`) using the Male+strap_on stand-in.
            }
            // finalize stage data, adding climax to last positions
            let tags = animation["tags"]
                .as_str()
                .and_then(|tags| {
                    let mut list: Vec<String> = Vec::new();
                    for raw in tags.split(',') {
                        let t = raw.trim();
                        if t.is_empty() {
                            continue;
                        }
                        // SLAL tags are case-insensitive; map to official spelling.
                        let t = canonical_tag(t);
                        if !contains_tag(&list, &t) {
                            list.push(t);
                        }
                    }
                    Some(list)
                })
                .unwrap_or_default();
            if let Some(anim_sound) = animation.get("sound").and_then(|v| v.as_str()) {
                let sound = anim_sound.trim();
                if !sound.is_empty() {
                    for stage in &mut scene.stages {
                        if stage.extra.sound.is_empty() {
                            stage.extra.sound = sound.to_string();
                        }
                    }
                }
            }
            let stage_extra = animation
                .get("stages")
                .or_else(|| animation.get("stage"))
                .and_then(|v| v.as_array());
            for (i, stage) in scene.stages.iter_mut().enumerate() {
                // NOTE: SLAL only has one flat tag list per animation (no per-stage
                // concept), so it belongs on the Scene, not duplicated onto every
                // Stage — Scene tags and Stage tags must stay mutually exclusive
                // (see `scene_builder_core::project::tags`). Stage tags are left
                // empty here; the author fills them in per-stage afterward.
                if let Some(extra_vec) = stage_extra {
                    for extra in extra_vec {
                        let n = extra["number"].as_i64().unwrap_or(-1);
                        // SLAL uses 1-based stage numbers; accept 0-based as a fallback
                        if n != (i as i64 + 1) && n != i as i64 {
                            continue;
                        }
                        // SLAL timer is seconds; SLSB / convert store milliseconds
                        let timer_sec = extra["timer"].as_f64().unwrap_or_default();
                        if timer_sec > 0.0 {
                            stage.extra.fixed_len =
                                (timer_sec as f32 * MS_PER_SECOND).round();
                        }
                        if let Some(sound) = extra.get("sound").and_then(|v| v.as_str()) {
                            let sound = sound.trim();
                            if !sound.is_empty() {
                                stage.extra.sound = sound.to_string();
                            }
                        }
                    }
                }
            }
            scene.tags = tags;
            // Name each stage after its HKX (minus the `_A<n>` token, keeping `_S<n>`) so the
            // graph shows meaningful names right after import instead of "Stage N".
            for stage in &mut scene.stages {
                if stage.extra.nav_text.trim().is_empty() {
                    let name = stage.name_from_first_hkx();
                    if !name.is_empty() {
                        stage.name = name;
                    }
                }
            }
            // build graph
            scene.root = scene.stages[0].id.clone();
            let mut prev_id: Option<NanoID> = None;
            for stage in scene.stages.iter_mut().rev() {
                let mut value = Node::default();
                if let Some(id) = prev_id {
                    value.dest = vec![id];
                }
                scene.graph.insert(stage.id.clone(), value);
                prev_id = Some(stage.id.clone());
            }
            // Mark climax after graph build (and keep top-level field for IPC;
            // extra.climax is skip_serialize).
            if let Some(last) = scene.stages.last_mut() {
                for position in &mut last.positions {
                    position.climax = true;
                    position.extra.climax = true;
                }
            }
            // add to prjct
            prjct.scenes.insert(scene.id.clone(), scene);
        }
        log::info!(
            "Loaded {} Animations from {}",
            prjct.scenes.len(),
            path.to_str().unwrap_or_default()
        );
        prjct.update_to_latest_version()?;
        Ok(prjct)
    }
}
