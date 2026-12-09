//! Reads, builds and writes a Behavior.hkx, and walks a tree for every AnimList in it.

#[cfg(test)]
#[path = "../../tests/unit/behavior_smoke.rs"]
mod smoke_tests;

use super::animlist::parse_animlist;
use crate::package::constants::KEEP_BEHAVIOR_XML;
use crate::hkx_pack::{hkx_bytes_to_xml, xml_to_hkx_bytes};
use super::paths::{behavior_path_for_list, is_fnis_animlist_layout, pack_name_from_list};
use super::race_events::{fixed_events_for_race, race_path_from_list};
use super::xml_graph::{build_behavior_xml, build_sequence_behavior_xml, SequenceAnim};
use super::BehaviorGenError;
use log::{info, warn};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Group parsed AnimList lines into sequences: `s` starts one, `+` continues it,
/// `b` lines become their own one-stage sequence.
pub(crate) fn group_sequence_lines(
    lines: &[super::animlist::AnimLine],
) -> Result<Vec<SequenceAnim>, BehaviorGenError> {
    let mut sequences: Vec<SequenceAnim> = Vec::new();
    for line in lines {
        match line.anim_type.as_str() {
            "s" => sequences.push(vec![line.clone()]),
            "+" => match sequences.last_mut() {
                Some(seq) => seq.push(line.clone()),
                None => {
                    return Err(BehaviorGenError::Parse(
                        super::animlist::AnimlistParseError {
                            line: 0,
                            message: "`+` continuation line before any `s` line".into(),
                        },
                    ))
                }
            },
            "b" => sequences.push(vec![line.clone()]),
            other => {
                return Err(BehaviorGenError::Skipped(format!(
                    "unsupported AnimList type `{other}`"
                )))
            }
        }
    }
    if sequences.iter().any(|s| s.is_empty()) {
        return Err(BehaviorGenError::EmptyList);
    }
    Ok(sequences)
}

/// Generate Behavior.hkx next to the natural behaviors folder for this list.
pub fn generate_behavior_for_list(list_path: &Path) -> Result<PathBuf, BehaviorGenError> {
    let file_name = list_path.file_name().and_then(|s| s.to_str()).unwrap_or("");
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
    let race = race_path_from_list(list_path).ok_or_else(|| {
        BehaviorGenError::InvalidLayout(format!(
            "could not parse race path from {}",
            list_path.display()
        ))
    })?;
    let fixed = fixed_events_for_race(&race);

    let xml = if lines.iter().all(|l| l.anim_type == "b") {
        build_behavior_xml(&pack, &lines, &fixed)
    } else {
        let sequences = group_sequence_lines(&lines)?;
        build_sequence_behavior_xml(&pack, &sequences, &fixed)
    };

    if let Some(parent) = out_hkx.parent() {
        fs::create_dir_all(parent)?;
    }

    let bytes = xml_to_hkx_bytes(&xml)?;

    // Write next to the destination, then rename into place so a failed write
    // never truncates an existing Behavior.hkx.
    let tmp_hkx = out_hkx.with_extension("hkx.slsb-tmp");
    if let Err(e) = fs::write(&tmp_hkx, &bytes).and_then(|_| fs::rename(&tmp_hkx, out_hkx)) {
        let _ = fs::remove_file(&tmp_hkx);
        return Err(e.into());
    }
    if KEEP_BEHAVIOR_XML || std::env::var_os("SLSB_KEEP_BEHAVIOR_XML").is_some() {
        // Decompile the .hkx we just wrote back into XML, the same way the CLI's
        // `hkx-to-xml` command would (`hkx_bytes_to_xml`). Writing the pre-pack
        // `xml` template directly used to diverge from that output (different
        // object order/formatting), which made it useless for diffing against a
        // reference pulled from a real .hkx.
        match hkx_bytes_to_xml(&bytes) {
            Ok(roundtripped) => {
                let _ = fs::write(out_hkx.with_extension("xml"), roundtripped);
            }
            Err(e) => warn!(
                "could not decompile {} back to XML for SLSB_KEEP_BEHAVIOR_XML: {e}",
                out_hkx.display()
            ),
        }
    }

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
    visit_lists(root, &mut |list| match generate_behavior_for_list(list) {
        Ok(path) => generated.push(path),
        Err(BehaviorGenError::Skipped(msg)) => {
            warn!("skipping {}: {msg}", list.display());
        }
        Err(e) => errors.push(format!("{}: {e}", list.display())),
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
