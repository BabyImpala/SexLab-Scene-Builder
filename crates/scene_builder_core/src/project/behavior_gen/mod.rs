//! Clean-room FNIS Behavior.hkx generation for P+ AnimLists.
//! See docs/behavior-gen-interop.md

#[cfg(test)]
#[path = "../../../tests/unit/behavior_smoke.rs"]
mod smoke_tests;

mod animlist;
mod pack;
mod race_events;
mod xml_graph;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use log::{info, warn};

use animlist::{parse_animlist, AnimlistParseError};
use pack::{xml_to_hkx, HkxPackError};
use race_events::{fixed_events_for_race, race_path_from_list};
use xml_graph::build_behavior_xml;

#[derive(Debug)]
pub enum BehaviorGenError {
    Io(io::Error),
    Parse(AnimlistParseError),
    Pack(HkxPackError),
    /// Expected skip (classic s/+, canine alias lists already filtered by path).
    Skipped(String),
    /// AnimList is not under `meshes/actors/.../animations/<pack>/`.
    InvalidLayout(String),
    EmptyList,
    /// One or more hard failures while walking a tree.
    Failed(String),
}

impl std::fmt::Display for BehaviorGenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Parse(e) => write!(f, "{e}"),
            Self::Pack(e) => write!(f, "{e}"),
            Self::Skipped(s) | Self::InvalidLayout(s) | Self::Failed(s) => write!(f, "{s}"),
            Self::EmptyList => write!(f, "AnimList has no animation lines"),
        }
    }
}

impl From<io::Error> for BehaviorGenError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<AnimlistParseError> for BehaviorGenError {
    fn from(e: AnimlistParseError) -> Self {
        Self::Parse(e)
    }
}

impl From<HkxPackError> for BehaviorGenError {
    fn from(e: HkxPackError) -> Self {
        Self::Pack(e)
    }
}

/// True when `list_path` is `.../meshes/actors/<race...>/animations/<pack>/FNIS_*_List.txt`.
fn is_fnis_animlist_layout(list_path: &Path) -> bool {
    let components: Vec<&str> = list_path.iter().filter_map(|c| c.to_str()).collect();
    let Some(meshes_idx) = components
        .iter()
        .position(|c| c.eq_ignore_ascii_case("meshes"))
    else {
        return false;
    };
    let Some(actors_idx) = components
        .iter()
        .position(|c| c.eq_ignore_ascii_case("actors"))
    else {
        return false;
    };
    let Some(anim_idx) = components
        .iter()
        .position(|c| c.eq_ignore_ascii_case("animations"))
    else {
        return false;
    };
    // meshes/actors/<≥1 race components>/animations/<pack>/file
    actors_idx == meshes_idx + 1
        && anim_idx > actors_idx + 1
        && components.len() == anim_idx + 3
}

/// Derive Behavior.hkx output path from an FNIS AnimList path.
pub fn behavior_path_for_list(list_path: &Path) -> Option<PathBuf> {
    let file_name = list_path.file_name()?.to_str()?;
    if !file_name.starts_with("FNIS_") || !file_name.ends_with("_List.txt") {
        return None;
    }
    // Skip canine alias lists (dog/wolf carry the graphs).
    if file_name.to_ascii_lowercase().contains("_canine_list.txt") {
        return None;
    }
    if !is_fnis_animlist_layout(list_path) {
        return None;
    }

    let stem = file_name.trim_end_matches("_List.txt");
    let behavior_name = format!("{stem}_Behavior.hkx");

    // .../animations/<pack>/FNIS_*_List.txt → .../behaviors[/ wolf]/FNIS_*_Behavior.hkx
    let anim_dir = list_path.parent()?;
    let actors_branch = anim_dir.parent()?.parent()?; // .../actors/<race_path>
    let is_wolf = file_name.to_ascii_lowercase().contains("_wolf_list.txt");
    let behavior_dir = if is_wolf {
        actors_branch.join("behaviors wolf")
    } else {
        actors_branch.join("behaviors")
    };
    Some(behavior_dir.join(behavior_name))
}

/// Pack folder name from AnimList directory (`.../animations/<pack>/`).
pub fn pack_name_from_list(list_path: &Path) -> Option<String> {
    list_path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .map(|s| s.to_string())
}

/// Generate Behavior.hkx next to the natural behaviors folder for this list.
pub fn generate_behavior_for_list(list_path: &Path) -> Result<PathBuf, BehaviorGenError> {
    let file_name = list_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    if file_name.to_ascii_lowercase().contains("_canine_list.txt") {
        return Err(BehaviorGenError::Skipped(
            "canine alias AnimList (dog/wolf carry Behavior graphs)".into(),
        ));
    }
    if !is_fnis_animlist_layout(list_path) {
        return Err(BehaviorGenError::InvalidLayout(format!(
            "AnimList must be under meshes/actors/<race>/animations/<pack>/: {}",
            list_path.display()
        )));
    }
    let out = behavior_path_for_list(list_path).ok_or_else(|| {
        BehaviorGenError::InvalidLayout(format!(
            "cannot map Behavior path for {}",
            list_path.display()
        ))
    })?;
    generate_behavior_to(list_path, &out)?;
    Ok(out)
}

pub fn generate_behavior_to(list_path: &Path, out_hkx: &Path) -> Result<(), BehaviorGenError> {
    let pack = pack_name_from_list(list_path).ok_or_else(|| {
        BehaviorGenError::InvalidLayout(format!(
            "cannot determine pack name from {}",
            list_path.display()
        ))
    })?;
    let text = fs::read_to_string(list_path)?;
    let lines = parse_animlist(&text)?;
    if lines.is_empty() {
        return Err(BehaviorGenError::EmptyList);
    }
    // v1: only singular `b` lines (P+). Reject classic s/+ so we do not write wrong graphs.
    if lines.iter().any(|l| l.anim_type != "b") {
        return Err(BehaviorGenError::Skipped(
            "behavior generator v1 supports only `b` AnimList lines (P+/SLSB); classic s/+ not yet implemented"
                .into(),
        ));
    }

    let race = race_path_from_list(list_path).ok_or_else(|| {
        BehaviorGenError::InvalidLayout(format!(
            "could not parse race path from {}",
            list_path.display()
        ))
    })?;
    let fixed = fixed_events_for_race(&race);
    let xml = build_behavior_xml(&pack, &lines, &fixed);

    if let Some(parent) = out_hkx.parent() {
        fs::create_dir_all(parent)?;
    }

    // Stage in a sibling dir with real .xml/.hkx extensions (serde-hkx requires
    // them), then rename the HKX into place so a failed pack never truncates
    // the destination.
    let staging_dir = out_hkx.with_extension("slsb-staging");
    let _ = fs::remove_dir_all(&staging_dir);
    fs::create_dir_all(&staging_dir)?;
    let staging_xml = staging_dir.join("Behavior.xml");
    let staging_hkx = staging_dir.join("Behavior.hkx");
    let keep_xml = std::env::var_os("SLSB_KEEP_BEHAVIOR_XML").is_some();
    let final_xml = out_hkx.with_extension("xml");

    let cleanup = || {
        let _ = fs::remove_dir_all(&staging_dir);
    };

    if let Err(e) = fs::write(&staging_xml, &xml) {
        cleanup();
        return Err(e.into());
    }
    if let Err(e) = xml_to_hkx(&staging_xml, &staging_hkx) {
        cleanup();
        return Err(e.into());
    }
    if let Err(e) = fs::rename(&staging_hkx, out_hkx) {
        cleanup();
        return Err(e.into());
    }
    if keep_xml {
        let _ = fs::rename(&staging_xml, &final_xml);
    }
    cleanup();

    info!(
        "Generated behavior {} from {}",
        out_hkx.display(),
        list_path.display()
    );
    Ok(())
}

/// Walk `root` for FNIS_*_List.txt and generate Behavior.hkx for each eligible list.
pub fn generate_behaviors_under(root: &Path) -> Result<Vec<PathBuf>, BehaviorGenError> {
    let mut generated = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    visit_lists(root, &mut |list| {
        match generate_behavior_for_list(list) {
            Ok(path) => generated.push(path),
            Err(BehaviorGenError::Skipped(msg)) => {
                warn!("skipping {}: {msg}", list.display());
            }
            Err(e) => errors.push(format!("{}: {e}", list.display())),
        }
    })?;
    if !errors.is_empty() {
        return Err(BehaviorGenError::Failed(errors.join("\n")));
    }
    Ok(generated)
}

fn visit_lists(dir: &Path, f: &mut dyn FnMut(&Path)) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            visit_lists(&path, f)?;
        } else if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            if name.starts_with("FNIS_") && name.ends_with("_List.txt") {
                f(&path);
            }
        }
    }
    Ok(())
}
