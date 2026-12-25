//! Writes an OStim pack: one node file per stage under `SKSE/Plugins/OStim/scenes`, and the
//! animation `.hkx` files the nodes use when they are included. Each export records the files it
//! wrote, so the next export can delete the ones for stages that were removed.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::{fs, io};

use serde_json::Value;

use super::anim::{
    listed_events, removed_animations, retire_att_lists, unplayed_animations, write_animations,
};
use super::checks::{check_expressions, check_links};
use super::extras::copy_pack_clips;
use super::layout::{node_ids, scene_folder, scenes_root};
use super::nodes::{Navigations, navigations, node_json, node_problems};
use crate::definitions::NanoID;
use crate::project::io::export::{ExportOptions, ExportReport};
use crate::project::package::Package;
use crate::project::package::scene::Scene;

/// Lists the files the last export of each source pack wrote: `<source>\t<path from pack root>`.
const MANIFEST: &str = ".slsb-ostim-files.txt";

impl Package {
    pub fn write_ostim_pack(
        &self,
        pack_root: &Path,
        opts: &ExportOptions,
    ) -> Result<ExportReport, String> {
        let list_folder = self.fnis_mod_name();
        let ids = node_ids(self);
        let mut warnings = Vec::new();
        let navs = navigations(self, &ids, &mut warnings).map_err(|e| e.to_string())?;
        check_links(self, &navs, &ids, &mut warnings);
        check_expressions(self, &opts.ostim.expressions, &mut warnings);
        // Packs exported into one folder only clean up their own files.
        let owner = self
            .ostim
            .get("source")
            .and_then(Value::as_str)
            .and_then(|source| Path::new(source).file_name())
            .map_or_else(
                || self.fnis_mod_name(),
                |name| name.to_string_lossy().into_owned(),
            );
        let (previous, others): (Vec<_>, Vec<_>) = read_manifest(pack_root)
            .into_iter()
            .partition(|(by, _)| by.as_ref().is_none_or(|by| *by == owner));
        let mut report = ExportReport::default();
        let mut written: Vec<String> = Vec::new();
        let add_on = self.ostim.get("add_on").and_then(Value::as_bool) == Some(true);

        let source = self.ostim.get("source").and_then(Value::as_str).map(Path::new);
        let source = source.filter(|source| source.is_dir());
        // Reading every source node is slow, so it is done once for both uses below.
        let unplayed = source
            .filter(|_| !add_on)
            .map_or_else(HashSet::new, |source| unplayed_animations(self, source));

        self.write_pack_merged(pack_root, |staging| {
            for scene in self.scenes.values() {
                for path in self.write_scene_nodes(staging, scene, &ids, &navs, &mut warnings)? {
                    written.push(rel_string(staging, &path));
                }
            }

            // An add-on does not own the meshes: its animations belong to the main pack.
            if add_on {
                warnings.push(
                    "Pack detected as an add-on, so no AnimList was written for it. \
                     If this pack has its own animations, it is misdetected: check that no \
                     sibling folder holds animations for it."
                        .to_string(),
                );
            } else {
                write_animations(
                    self,
                    pack_root,
                    staging,
                    opts,
                    &mut report,
                    &mut warnings,
                    &mut written,
                    &list_folder,
                    &unplayed,
                )?;
            }
            if let Some(source) = source
                && !add_on
                && opts.include_hkx.is_some()
            {
                let removed = removed_animations(&unplayed, source);
                copy_pack_clips(source, pack_root, staging, &removed)?;
            }
            let lines: Vec<String> = others
                .iter()
                .filter_map(|(by, rel)| Some(format!("{}\t{rel}", by.as_ref()?)))
                .chain(written.iter().map(|rel| format!("{owner}\t{rel}")))
                .collect();
            fs::write(staging.join(MANIFEST), lines.join("\n"))?;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        retire_att_lists(pack_root, &list_folder);

        // Files from the last export that this one no longer writes belonged to removed stages.
        let current: HashSet<&String> =
            written.iter().chain(others.iter().map(|(_, rel)| rel)).collect();
        let stale: Vec<&String> = previous
            .iter()
            .map(|(_, rel)| rel)
            .filter(|rel| !current.contains(rel))
            .collect();
        // Animations the source's animlists list stay, even when their stage was removed.
        // Only worth walking the source when there is something to delete.
        let listed = source
            .filter(|_| !stale.is_empty())
            .map(listed_events)
            .unwrap_or_default();
        let kept = |rel: &str| {
            let rel = rel.to_ascii_lowercase();
            let name = rel.rsplit('/').next().unwrap_or_default();
            name.strip_suffix(".hkx").is_some_and(|stem| listed.contains(stem))
        };
        for rel in stale.into_iter().filter(|rel| !kept(rel)) {
            let _ = fs::remove_file(pack_root.join(rel));
        }

        for warning in &warnings {
            log::warn!("{warning}");
        }
        Ok(report)
    }

    /// Writes only the node files of the chosen scenes: no animations, pack files or cleanup.
    /// Returns how many files were written.
    pub fn write_ostim_json(
        &self,
        pack_root: &Path,
        scenes: &[NanoID],
        expressions: &[String],
    ) -> Result<usize, String> {
        let ids = node_ids(self);
        let mut warnings = Vec::new();
        let navs = navigations(self, &ids, &mut warnings).map_err(|e| e.to_string())?;
        check_links(self, &navs, &ids, &mut warnings);
        check_expressions(self, expressions, &mut warnings);
        let mut count = 0;
        self.write_pack_merged(pack_root, |staging| {
            for scene in self.scenes.values().filter(|s| scenes.contains(&s.id)) {
                count += self
                    .write_scene_nodes(staging, scene, &ids, &navs, &mut warnings)?
                    .len();
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
        for warning in &warnings {
            log::warn!("{warning}");
        }
        Ok(count)
    }

    /// One node file per stage of `scene`, under `base`. Returns the paths written.
    fn write_scene_nodes(
        &self,
        base: &Path,
        scene: &Scene,
        ids: &HashMap<NanoID, String>,
        navs: &Navigations,
        warnings: &mut Vec<String>,
    ) -> io::Result<Vec<PathBuf>> {
        let modpack = match self.pack_name.trim() {
            "" => self.fnis_mod_name(),
            name => name.to_string(),
        };
        // An add-on option keeps its own folder, as it had in the source install.
        let option = scene.ostim.get("option").and_then(Value::as_str).unwrap_or_default();
        let base = if option.is_empty() {
            base.to_path_buf()
        } else {
            base.join(option)
        };
        let root = scenes_root(&base);
        let folder = scene_folder(scene);
        let mut written = Vec::new();

        for stage in &scene.stages {
            let Some(id) = ids.get(&stage.id) else {
                continue;
            };
            // Imported stages go back to their source file. New stages get a new file.
            let rel = stage
                .ostim
                .get("path")
                .and_then(Value::as_str)
                .filter(|p| !p.is_empty())
                .map_or_else(|| format!("{folder}/{id}.json"), |p| renamed(p, id));
            let path = root.join(&rel);
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            let json = node_json(scene, stage, id, &modpack, navs, warnings);
            for problem in node_problems(&json) {
                warnings.push(format!("{id}: {problem}"));
            }
            let text = serde_json::to_string_pretty(&json)
                .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;
            fs::write(&path, text)?;
            written.push(path);
        }
        Ok(written)
    }
}

/// The source file of an imported node, renamed if its id was changed (the file name is the id).
fn renamed(rel: &str, id: &str) -> String {
    let (dir, file) = rel.rsplit_once('/').map_or(("", rel), |(d, f)| (d, f));
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    if stem.eq_ignore_ascii_case(id) {
        rel.to_string()
    } else if dir.is_empty() {
        format!("{id}.json")
    } else {
        format!("{dir}/{id}.json")
    }
}

/// `(source, path)` per line. Older manifests name no source.
fn read_manifest(pack_root: &Path) -> Vec<(Option<String>, String)> {
    fs::read_to_string(pack_root.join(MANIFEST))
        .map(|text| {
            text.lines()
                .filter(|l| !l.is_empty())
                .map(|line| match line.split_once('\t') {
                    Some((by, rel)) => (Some(by.to_string()), rel.to_string()),
                    None => (None, line.to_string()),
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `path` under `base`, with `/` separators.
pub(super) fn rel_string(base: &Path, path: &Path) -> String {
    let rel: PathBuf = path.strip_prefix(base).unwrap_or(path).to_path_buf();
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}
