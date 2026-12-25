//! Animation side of an OStim export: the `.hkx` clips and the FNIS animlist that registers them.
//! A clip is one animation (a speed of a stage) for one actor. Its file is `<animation>_<actor>.hkx`
//! in the actor's race folder, under `animations/<pack>/<scene folder>/`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::{fs, io};

use serde_json::{Map, Value};

use super::extras::{files_under, find_dirs, is_node_file};
use super::layout::scene_folder;
use super::nodes::is_built;
use super::scenes::rel_string;
use crate::behavior_gen::hkx::copy::copy_files;
use crate::behavior_gen::hkx::include::furniture_twin;
use crate::definitions::racekeys::map_race_to_folder;
use crate::project::fnis::write::make_fnis_line;
use crate::project::io::export::{ExportOptions, ExportReport};
use crate::project::ostim::animlist::{ListedLine, default_list_name, listed_lines};
use crate::project::ostim::events::{actor_event, animation_base};
use crate::project::ostim::hkx_copy::{HkxCopy, plan_hkx};
use crate::project::package::Package;

pub struct Clip {
    pub animation: String,
    pub actor: usize,
    /// Folder under `meshes/actors/`, from the actor's race.
    pub race_folder: String,
    /// The scene's folder, under `animations/<pack>/`.
    pub folder: String,
    /// Transition clips play once.
    pub one_shot: bool,
    /// Other names the clip's file may have in the source, such as a SexLab `_A#_S#` event.
    pub sources: Vec<String>,
}

/// Every clip the stages play: one per speed and actor. The race comes from the scene's saved
/// positions, since a position's own race is not saved with the project.
pub fn clips(package: &Package, warnings: &mut Vec<String>) -> Vec<Clip> {
    let mut clips: Vec<Clip> = Vec::new();
    // `(actor, race folder, scene folder, lowercased animation)` of every clip so far.
    let mut seen: HashSet<(usize, String, String, String)> = HashSet::new();
    for scene in package.scenes.values() {
        let folder = scene_folder(scene);
        for stage in &scene.stages {
            // External animations belong to another mod, so there is nothing to copy or list.
            if stage.ostim.get("external").and_then(Value::as_bool) == Some(true) {
                continue;
            }
            let mut animations: Vec<String> = stage
                .ostim
                .get("speeds")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|speed| speed.get("animation").and_then(Value::as_str))
                .filter(|animation| !animation.is_empty())
                .map(str::to_string)
                .collect();
            if animations.is_empty() && is_built(stage) {
                // A stage built in the app: the first position's event names its animation.
                animations.extend(
                    stage
                        .positions
                        .first()
                        .and_then(|p| p.event.first())
                        .and_then(|event| animation_base(event)),
                );
            }
            let one_shot = stage
                .ostim
                .get("destination")
                .and_then(Value::as_str)
                .is_some_and(|d| !d.is_empty());

            for (slot, position) in stage.positions.iter().enumerate() {
                let race = scene
                    .positions
                    .get(slot)
                    .map(|info| info.race.as_str())
                    .filter(|race| !race.is_empty())
                    .unwrap_or(position.race.as_str());
                let Ok(race_folder) = map_race_to_folder(race) else {
                    warnings.push(format!(
                        "{}: no animation folder for race \"{race}\", its clips were left out",
                        stage.name
                    ));
                    continue;
                };
                let actor = position
                    .ostim
                    .get("animationIndex")
                    .and_then(Value::as_u64)
                    .map_or(slot, |i| i as usize);
                for animation in &animations {
                    let key = (
                        actor,
                        race_folder.clone(),
                        folder.clone(),
                        animation.to_ascii_lowercase(),
                    );
                    if seen.insert(key) {
                        clips.push(Clip {
                            animation: animation.clone(),
                            actor,
                            race_folder: race_folder.clone(),
                            folder: folder.clone(),
                            one_shot,
                            sources: position.event.clone(),
                        });
                    }
                }
            }
        }
    }
    clips
}

/// Lowercased words of the source's animlist lines, which include every event they list.
pub fn listed_events(source: &Path) -> HashSet<String> {
    let mut events = HashSet::new();
    for (file, rel) in files_under(source) {
        let name = rel.rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
        let animlist = (name.starts_with("att_") && name.ends_with("animlist.txt"))
            || (name.starts_with("fnis_") && name.ends_with("list.txt"));
        if !animlist {
            continue;
        }
        let text = fs::read_to_string(file).unwrap_or_default();
        let lines = text.lines().filter(|line| !line.starts_with('\''));
        events.extend(lines.flat_map(str::split_whitespace).map(str::to_ascii_lowercase));
    }
    events
}

/// The `unplayed` animations that the source's animlists do not list either.
pub fn removed_animations(unplayed: &HashSet<String>, source: &Path) -> HashSet<String> {
    let mut removed = unplayed.clone();
    for event in listed_events(source) {
        if let Some((animation, _)) = event.rsplit_once('_') {
            removed.remove(animation);
        }
    }
    removed
}

/// Lowercased names of the animations the source's node files play and no stage plays any more.
pub fn unplayed_animations(package: &Package, source: &Path) -> HashSet<String> {
    let names = |node: &Map<String, Value>| -> Vec<String> {
        node.get("speeds")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|speed| speed.get("animation").and_then(Value::as_str))
            .map(str::to_ascii_lowercase)
            .collect()
    };
    let mut removed: HashSet<String> = files_under(source)
        .into_iter()
        .filter(|(_, rel)| is_node_file(rel))
        .filter_map(|(file, _)| fs::read_to_string(file).ok())
        .filter_map(|text| {
            let text = text.trim_start_matches('\u{feff}');
            serde_json::from_str::<Map<String, Value>>(text).ok()
        })
        .flat_map(|node| names(&node))
        .collect();
    for clip in clips(package, &mut Vec::new()) {
        removed.remove(&clip.animation.to_ascii_lowercase());
    }
    // External stages have no clips, but still play their animations.
    for stage in package.scenes.values().flat_map(|scene| &scene.stages) {
        for name in names(&stage.ostim) {
            removed.remove(&name);
        }
    }
    removed
}

/// Whether a `.hkx` stem (`<animation>_<actor>`) belongs to a removed animation.
pub fn is_removed(stem: &str, removed: &HashSet<String>) -> bool {
    stem.rsplit_once('_').is_some_and(|(animation, actor)| {
        actor.bytes().all(|b| b.is_ascii_digit())
            && removed.contains(&animation.to_ascii_lowercase())
    })
}

/// Copies the clips' `.hkx` files (when an index is given) and writes each race folder's FNIS
/// animlist. Files written are added to `written`, as paths relative to the pack root.
pub fn write_animations(
    package: &Package,
    pack_root: &Path,
    staging: &Path,
    opts: &ExportOptions,
    report: &mut ExportReport,
    warnings: &mut Vec<String>,
    written: &mut Vec<String>,
    list_folder: &str,
    unplayed: &HashSet<String>,
) -> io::Result<()> {
    let clips = clips(package, warnings);
    if clips.is_empty() {
        return Ok(());
    }
    let pack = package.fnis_mod_name();
    let source = package.ostim.get("source").and_then(Value::as_str).map(Path::new);
    let mut by_race: BTreeMap<String, Vec<&Clip>> = BTreeMap::new();
    for clip in &clips {
        by_race.entry(clip.race_folder.clone()).or_default().push(clip);
    }

    let mut jobs = Vec::new();
    let mut planned = Vec::new();

    for (race, race_clips) in by_race {
        let rel_dir = format!("meshes/actors/{race}/animations/{pack}");
        let list_rel = format!("meshes/actors/{race}/animations/{list_folder}");
        let existing_dir = pack_root.join(&list_rel);

        // The lines the source's animlist (or the pack's own, when there is no source) names,
        // with the pack's earlier list overriding them. They are read as data and written again.
        // The source's folder may be spelled differently (`Animations`), so match it without case.
        let source_text = source.and_then(|s| {
            find_dirs(s, &format!("meshes/actors/{race}/animations/{pack}"))
                .iter()
                .find_map(|dir| animlist_text(dir, &pack))
        });
        let pack_text = animlist_text(&existing_dir, list_folder);
        let base = listed_lines(
            source_text.as_deref().or(pack_text.as_deref()).unwrap_or(""),
            &pack,
        );
        let own: HashMap<String, ListedLine> =
            listed_lines(pack_text.as_deref().unwrap_or(""), &pack)
                .into_iter()
                .map(|line| (line.event.to_ascii_lowercase(), line))
                .collect();
        let known: HashMap<String, String> = base
            .iter()
            .map(|line| (line.event.to_ascii_lowercase(), line.folder.clone()))
            .chain(own.iter().map(|(key, line)| (key.clone(), line.folder.clone())))
            .collect();

        // A clip goes in the folder the animlist names for its event, else where the source pack
        // has it, else its scene's.
        let in_source = source
            .map(|source| hkx_folders(&source.join(&rel_dir)))
            .unwrap_or_default();
        let placed: Vec<(&Clip, String)> = race_clips
            .iter()
            .map(|clip| {
                let event = actor_event(&clip.animation, clip.actor);
                let folder = known
                    .get(&event.to_ascii_lowercase())
                    .or_else(|| in_source.get(&event.to_ascii_lowercase()))
                    .cloned()
                    .unwrap_or_else(|| clip.folder.clone());
                (*clip, folder)
            })
            // OStim registers its built-in events itself. Drop a clip only when it is one of those
            // AND the pack has no file for it: a pack's own .hkx under a built-in name must still
            // be listed, or every clip of an OStim-to-OStim export disappears.
            .filter(|(clip, _)| {
                let key = actor_event(&clip.animation, clip.actor).to_ascii_lowercase();
                !opts.ostim.events.contains(&key)
                    || known.contains_key(&key)
                    || in_source.contains_key(&key)
                    || source.is_some_and(|s| {
                        find_dirs(s, "meshes/actors")
                            .iter()
                            .any(|d| hkx_folders(d).contains_key(&key))
                    })
            })
            .collect();

        if let Some(index) = &opts.include_hkx {
            let mut by_folder: BTreeMap<&str, Vec<HkxCopy>> = BTreeMap::new();
            for (clip, folder) in &placed {
                let event = actor_event(&clip.animation, clip.actor);
                let mut sources = vec![event.clone()];
                for other in &clip.sources {
                    if !sources.iter().any(|s| s.eq_ignore_ascii_case(other)) {
                        sources.push(other.clone());
                    }
                }
                // A furniture variant's clip is its non-F twin, tried last.
                if let Some(twin) = furniture_twin(&event) {
                    if !sources.iter().any(|s| s.eq_ignore_ascii_case(&twin)) {
                        sources.push(twin);
                    }
                }
                by_folder.entry(folder.as_str()).or_default().push(HkxCopy {
                    sources,
                    target: event,
                });
            }
            for (folder, copies) in by_folder {
                let dir = staging.join(&rel_dir).join(folder);
                let copied = plan_hkx(index, &dir, &copies, &mut jobs)?;
                report.hkx_copied += copied.copied;
                for missing in copied.missing {
                    if !report.hkx_missing.contains(&missing) {
                        report.hkx_missing.push(missing);
                    }
                }
                for fallback in copied.fallbacks {
                    if !report.hkx_fallbacks.contains(&fallback) {
                        report.hkx_fallbacks.push(fallback);
                    }
                }
                planned.extend(copies.iter().map(|copy| dir.join(format!("{}.hkx", copy.target))));
            }
        }

        // The rows of the list: source-listed events that no stage removed, then the clips the
        // stages play. Each line is built the way the SLAL export builds its lines.
        let mut rows: Vec<ListedLine> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        for line in base {
            let key = line.event.to_ascii_lowercase();
            if is_removed(&key, unplayed) || !seen.insert(key.clone()) {
                continue;
            }
            rows.push(own.get(&key).cloned().unwrap_or(line));
        }
        for (clip, folder) in &placed {
            let event = actor_event(&clip.animation, clip.actor);
            if seen.insert(event.to_ascii_lowercase()) {
                rows.push(ListedLine {
                    file: event.clone(),
                    event,
                    folder: folder.clone(),
                    dir: folder.replace('/', "\\"),
                    one_shot: clip.one_shot,
                });
            }
        }
        let mut body = String::new();
        for row in &rows {
            let options = if row.one_shot { "a,Tn" } else { "Tn" };
            let file = match row.dir.as_str() {
                "" => row.file.clone(),
                dir => format!("{dir}\\{}", row.file),
            };
            body.push_str(&make_fnis_line("b", &row.event, &file, "", options, &[]));
            body.push_str("\r\n");
        }
        if !body.is_empty() {
            let list = staging.join(&list_rel).join(default_list_name(list_folder));
            if let Some(dir) = list.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::write(&list, body)?;
        }
    }

    copy_files(&jobs)?;
    for file in planned {
        if file.exists() {
            written.push(rel_string(staging, &file));
        }
    }
    Ok(())
}

/// Lowercased stem of every `.hkx` under `dir` -> its folder relative to `dir`, using `/`.
fn hkx_folders(dir: &Path) -> HashMap<String, String> {
    let mut folders = HashMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in fs::read_dir(&current).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("hkx")) {
                if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    folders.insert(stem.to_ascii_lowercase(), rel_string(dir, &current));
                }
            }
        }
    }
    folders
}

/// Text of the pack's animlist in `dir`, if it has one.
fn animlist_text(dir: &Path, pack: &str) -> Option<String> {
    let name = existing_animlist_name(dir, pack)?;
    fs::read_to_string(dir.join(name)).ok()
}

/// The pack's animlist in `dir`: its `FNIS_<pack>_List.txt`, or an older `ATT_*animlist.txt`.
fn existing_animlist_name(dir: &Path, pack: &str) -> Option<String> {
    let default = default_list_name(pack);
    let mut names: Vec<String> = fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| {
            let lower = name.to_ascii_lowercase();
            name.eq_ignore_ascii_case(&default)
                || (lower.starts_with("att_") && lower.ends_with("animlist.txt"))
        })
        .collect();
    names.sort();
    names
        .iter()
        .find(|name| name.eq_ignore_ascii_case(&default))
        .or_else(|| names.first())
        .cloned()
}

/// Removes the `ATT_*animlist.txt` lists of earlier exports from the pack once its FNIS list is
/// written. Their lines were merged into that list, so nothing is lost. Runs after the merge.
pub(super) fn retire_att_lists(pack_root: &Path, pack: &str) {
    let mut stack = vec![pack_root.join("meshes/actors")];
    while let Some(dir) = stack.pop() {
        let in_animations = dir
            .parent()
            .and_then(|p| p.file_name())
            .is_some_and(|n| n.eq_ignore_ascii_case("animations"));
        let is_pack_dir =
            in_animations && dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case(pack));
        if is_pack_dir && dir.join(default_list_name(pack)).is_file() {
            for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if name.starts_with("att_") && name.ends_with("animlist.txt") {
                    let _ = fs::remove_file(entry.path());
                }
            }
        }
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                stack.push(entry.path());
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/export/anim.rs"]
mod tests;
