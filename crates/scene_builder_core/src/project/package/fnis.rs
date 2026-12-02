use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    sync::OnceLock,
};

use regex::Regex;
use super::crud::Package;

/// Split animation object string (comma-separated or space-separated).
pub fn split_anim_objs(anim_obj: &str) -> Vec<String> {
    // Accept comma-separated (SLSB JSON) and space-separated (FNIS / paste) forms.
    anim_obj
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|x| x.trim().to_string())
        .filter(|x| !x.is_empty())
        .collect()
}

/// Get FNIS race key aliases for folder grouping.
fn fnis_race_aliases(race: &str) -> Vec<&str> {
    match race {
        "Canine" => vec!["Canine", "Dog", "Wolf"],
        "Dog" | "Wolf" => vec![race, "Canine"],
        "Chaurus" | "Chaurus Reaper" => vec!["Chaurus"],
        "Spider" | "Large Spider" | "Giant Spider" => vec!["Spider"],
        "Boar" | "Boar (Mounted)" | "Boar (Any)" => vec!["Boar (Any)"],
        _ => vec![race],
    }
}

/// Insert FNIS lines with race aliases.
fn insert_fnis_race_lines<'a>(
    events: &mut HashMap<&'a str, Vec<String>>,
    race: &'a str,
    lines: Vec<String>,
) {
    for key in fnis_race_aliases(race) {
        events
            .entry(key)
            .and_modify(|list| list.extend(lines.iter().cloned()))
            .or_insert_with(|| lines.clone());
    }
}

/// Write a single line with CRLF ending for FNIS compatibility.
pub fn write_fnis_line(file: &mut BufWriter<fs::File>, line: &str) -> Result<(), std::io::Error> {
    file.write_all(line.as_bytes())?;
    file.write_all(b"\r\n")?;
    Ok(())
}

/// Flush FNIS event lists to per-race files on disk.
pub fn flush_fnis_lists(
    root_dir: &Path,
    pack_name: &str,
    events: &HashMap<&str, Vec<String>>,
    slal_header: bool,
) -> Result<(), std::io::Error> {
    for (racekey, anim_events) in events {
        let target_folder = crate::racekeys::map_race_to_folder(racekey)
            .expect(format!("Cannot find folder for RaceKey {}", racekey).as_str());
        // Join component-wise so Linux and Windows both get meshes/actors/<race>/...
        // (a single "meshes\\actors\\..." string is one path segment on Unix).
        let mut path = root_dir.join("meshes").join("actors");
        for part in target_folder.split(['/', '\\']).filter(|p| !p.is_empty()) {
            path.push(part);
        }
        path.push("animations");
        path.push(pack_name);
        let crt = Path::new(&target_folder)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(target_folder.as_str());
        fs::create_dir_all(&path)?;

        let create = |file_path: PathBuf| -> Result<(), std::io::Error> {
            let name = file_path.to_str().unwrap_or("NONE").to_string();
            let file = fs::File::create(file_path)?;
            let mut file = BufWriter::new(file);
            // FNIS / Pandora AnimLists on Windows are CRLF; LF-only lists are often ignored.
            if slal_header {
                write_fnis_line(&mut file, "Version V1.0")?;
                write_fnis_line(&mut file, "")?;
            }
            log::info!("Adding {} lines to race {} (file: {})", anim_events.len(), racekey, name);
            for anim_event in anim_events {
                write_fnis_line(&mut file, anim_event)?;
            }
            Ok(())
        };
        match crt {
            "character" => create(path.join(format!("FNIS_{}_List.txt", pack_name))),
            "canine" => match *racekey {
                "Canine" => create(path.join(format!("FNIS_{}_canine_List.txt", pack_name))),
                "Dog" => create(path.join(format!("FNIS_{}_dog_List.txt", pack_name))),
                _ => create(path.join(format!("FNIS_{}_wolf_List.txt", pack_name))),
            },
            _ => create(path.join(format!("FNIS_{}_{}_List.txt", pack_name, crt))),
        }?;
    }
    Ok(())
}

impl Package {
    /// Write SLSB-format FNIS AnimList files.
    pub(crate) fn write_fnis_files_slsb(&self, root_dir: &Path) -> Result<(), std::io::Error> {
        use crate::project::serialize::make_fnis_lines;

        let mut events: HashMap<&str, Vec<String>> = HashMap::new();
        let mut control: HashSet<&str> = HashSet::from(["__BLANK__", "__DEFAULT__"]);
        for (_, scene) in &self.scenes {
            if scene.has_warnings {
                continue;
            }
            assert_eq!(
                scene
                    .stages
                    .first()
                    .expect(&format!("Scene {} has 0 Stages", scene.id.0))
                    .positions
                    .len(),
                scene.positions.len()
            );
            for stage in &scene.stages {
                for i in 0..stage.positions.len() {
                    let stage_position = &stage.positions[i];
                    let scene_position = &scene.positions[i];
                    let event = &stage_position.event[0];
                    if control.contains(event.as_str()) {
                        continue;
                    }
                    control.insert(event);
                    let lines = make_fnis_lines(
                        &stage_position.event,
                        &self.prefix_hash.0,
                        stage.extra.fixed_len > 0.0,
                        &split_anim_objs(&stage_position.anim_obj),
                    );
                    insert_fnis_race_lines(&mut events, scene_position.race.as_str(), lines);
                }
            }
        }
        flush_fnis_lists(root_dir, &self.fnis_mod_name(), &events, false)
    }

    /// Write SLAL-format FNIS AnimList files.
    pub fn write_fnis_files_slal(&self, root_dir: &Path) -> Result<(), String> {
        use crate::project::serialize::make_fnis_lines_slal_sequence;

        let branching = self.branching_scene_names();
        if !branching.is_empty() {
            return Err(format!(
                "SLAL FNIS export requires linear stage chains. Branching scenes: {}",
                branching.join(", ")
            ));
        }

        let name_scenes = self.slal_name_scene_ids();
        let mut events: HashMap<&str, Vec<String>> = HashMap::new();
        for scene in self
            .scenes
            .values()
            .filter(|s| !s.has_warnings && !s.stages.is_empty())
        {
            let use_names = name_scenes.contains(&scene.id.0);
            let stages = super::export_slal::linear_stage_order(scene)?;
            let anim_id = sanitize_anim_id(&scene.name, &format!("Scene_{}", scene.id.0));

            for actor_idx in 0..scene.positions.len() {
                let race = scene.positions[actor_idx].race.as_str();
                let mut stage_rows: Vec<(String, String, Vec<String>, bool)> = Vec::new();
                for stage in &stages {
                    let pos = stage.positions.get(actor_idx).ok_or_else(|| {
                        format!(
                            "Scene '{}' missing position {} on a stage",
                            anim_id,
                            actor_idx + 1
                        )
                    })?;
                    let file = pos
                        .event
                        .first()
                        .cloned()
                        .filter(|s| !s.is_empty())
                        .ok_or_else(|| {
                            format!(
                                "Scene '{}' actor {} has an empty anim event",
                                anim_id,
                                actor_idx + 1
                            )
                        })?;
                    if file == "__BLANK__" || file == "__DEFAULT__" {
                        stage_rows.clear();
                        break;
                    }
                    let event = super::export_slal::position_slal_event(pos, use_names)
                        .unwrap_or_else(|| file.clone());
                    stage_rows.push((
                        event,
                        file,
                        split_anim_objs(&pos.anim_obj),
                        stage.extra.fixed_len > 0.0,
                    ));
                }
                if stage_rows.is_empty() {
                    continue;
                }
                let lines = make_fnis_lines_slal_sequence(&anim_id, &stage_rows);
                insert_fnis_race_lines(&mut events, race, lines);
            }
        }

        flush_fnis_lists(root_dir, &self.fnis_mod_name(), &events, true).map_err(|e| e.to_string())
    }
}

/// Strip `_A#_S#` actor/stage suffix from event ID (e.g., "B_B_CGGrind_A1_S1" → "B_B_CGGrind").
/// Returns `None` if the pattern doesn't match.
pub fn strip_actor_stage_suffix(event: &str) -> Option<String> {
    static SUFFIX_RE: OnceLock<Regex> = OnceLock::new();
    let re = SUFFIX_RE.get_or_init(|| Regex::new(r"_(A\d+_S\d+)$").expect("static regex is valid"));
    let caps = re.captures(event)?;
    let base = &event[..caps.get(0).unwrap().start()];
    if base.is_empty() {
        None
    } else {
        Some(base.to_string())
    }
}

/// Sanitize string to alphanumeric + underscores for animation IDs.
pub fn sanitize_anim_id(name: &str, fallback: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .trim_matches('_')
        .to_string();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}
