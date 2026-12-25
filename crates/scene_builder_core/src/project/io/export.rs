use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::super::constants::{SLAL_JSON_DIR, SLSB_SOURCE_DIR};
use super::super::ostim::library::OstimLibrary;
use super::super::package::Package;
use crate::behavior_gen::hkx::include::copy_animation_hkx_under;
use crate::behavior_gen::hkx::index::HkxIndex;

/// Which format(s) to write when exporting a `Package`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportKind {
    SLR,
    SLAL,
    Both,
    /// OStim node files under `SKSE/Plugins/OStim/scenes`.
    OStim,
    /// SLR, SLAL and OStim, each in its own folder.
    All,
}

#[derive(Clone, Default)]
pub struct ExportOptions {
    pub include_hkx: Option<HkxIndex>,
    pub include_slsb_json: bool,
    pub ostim: OstimLibrary,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExportReport {
    pub hkx_copied: usize,
    pub hkx_missing: Vec<String>,
    /// Entries whose file came from a twin name (`entry <- twin`), so they are not the clip's own file.
    pub hkx_fallbacks: Vec<String>,
}

impl ExportReport {
    pub fn merge(&mut self, other: ExportReport) {
        self.hkx_copied += other.hkx_copied;
        for m in other.hkx_missing {
            if !self.hkx_missing.iter().any(|x| x.eq_ignore_ascii_case(&m)) {
                self.hkx_missing.push(m);
            }
        }
        for f in other.hkx_fallbacks {
            if !self.hkx_fallbacks.contains(&f) {
                self.hkx_fallbacks.push(f);
            }
        }
    }
}

pub(crate) fn bundle_hkx(
    staging: &Path,
    opts: &ExportOptions,
    report: &mut ExportReport,
) -> Result<(), std::io::Error> {
    let Some(index) = &opts.include_hkx else {
        return Ok(());
    };
    let copied = copy_animation_hkx_under(staging, index)?;
    for stem in &copied.missing {
        log::warn!("no .hkx found for animation `{stem}`; not included in the pack");
    }
    log::info!(
        "Copied {} animation .hkx file(s) into the pack",
        copied.copied
    );
    for fallback in &copied.fallbacks {
        log::warn!("animation file `{fallback}` taken from its furniture twin");
    }
    report.merge(ExportReport {
        hkx_copied: copied.copied,
        hkx_missing: copied.missing,
        hkx_fallbacks: copied.fallbacks,
    });
    Ok(())
}

/// Allow semver dots in `.slr` version segments.
pub fn sanitize_slr_version(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim_matches(|c| c == '_' || c == '.')
        .to_string();
    cleaned
        .split('_')
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("_")
}

impl Package {
    /// Resolve write roots under `{parent_folder}/{PackName}/`.
    pub fn resolve_export_paths(
        &self,
        parent_folder: &Path,
        kind: ExportKind,
    ) -> (PathBuf, Vec<PathBuf>) {
        let pack_root = parent_folder.join(self.fnis_mod_name());
        let write_roots = match kind {
            ExportKind::SLR | ExportKind::SLAL | ExportKind::OStim => vec![pack_root.clone()],
            ExportKind::Both => {
                // SLR and SLAL FNIS list formats clash in the same tree
                vec![pack_root.join("SLR"), pack_root.join("SLAL")]
            }
            ExportKind::All => vec![
                pack_root.join("SLR"),
                pack_root.join("SLAL"),
                pack_root.join("OStim"),
            ],
        };
        (pack_root, write_roots)
    }

    pub fn export_into(
        &self,
        pack_root: &Path,
        kind: ExportKind,
        opts: &ExportOptions,
    ) -> Result<ExportReport, String> {
        // Single-format exports keep the project file where that format reads it.
        // Multi-format exports put every pack's file in `_projects` beside the format folders.
        let packs_opts = ExportOptions {
            include_hkx: opts.include_hkx.clone(),
            include_slsb_json: false,
            ostim: opts.ostim.clone(),
        };
        let report = self.export_packs(pack_root, kind, &packs_opts)?;
        if opts.include_slsb_json {
            let dir = match kind {
                ExportKind::SLR => pack_root.join(SLSB_SOURCE_DIR),
                ExportKind::SLAL => pack_root.join(SLAL_JSON_DIR),
                ExportKind::OStim => pack_root.join("SKSE/Plugins/OStim/source"),
                ExportKind::Both | ExportKind::All => pack_root.join("_projects"),
            };
            self.write_slsb_json_to(&dir).map_err(|e| e.to_string())?;
        }
        Ok(report)
    }

    fn export_packs(
        &self,
        pack_root: &Path,
        kind: ExportKind,
        opts: &ExportOptions,
    ) -> Result<ExportReport, String> {
        match kind {
            ExportKind::SLR => self.build(pack_root.to_path_buf(), opts).map_err(|e| e.to_string()),
            ExportKind::SLAL => self.write_slal_pack(pack_root, opts),
            ExportKind::OStim => self.write_ostim_pack(pack_root, opts),
            ExportKind::Both => {
                let mut report =
                    self.build(pack_root.join("SLR"), opts).map_err(|e| e.to_string())?;
                report.merge(self.write_slal_pack(&pack_root.join("SLAL"), opts)?);
                Ok(report)
            }
            ExportKind::All => {
                let mut report =
                    self.build(pack_root.join("SLR"), opts).map_err(|e| e.to_string())?;
                report.merge(self.write_slal_pack(&pack_root.join("SLAL"), opts)?);
                report.merge(self.write_ostim_pack(&pack_root.join("OStim"), opts)?);
                Ok(report)
            }
        }
    }

    pub fn build(
        &self,
        root_dir: PathBuf,
        opts: &ExportOptions,
    ) -> Result<ExportReport, std::io::Error> {
        log::info!("Compiling project {}", self.pack_name);
        let mut report = ExportReport::default();
        let started = Instant::now();
        self.write_pack_merged(&root_dir, |staging| {
            timed("Writing .slr", || self.write_binary_file(staging))?;
            timed("Writing AnimLists", || self.write_fnis_files_slr(staging))?;
            timed("Generating behaviors", || self.generate_behaviors(staging))?;
            timed("Copying animations", || {
                bundle_hkx(staging, opts, &mut report)
            })?;
            Ok(())
        })?;
        log::info!(
            "Successfully compiled {} in {:.1?}",
            root_dir.to_str().unwrap_or_default(),
            started.elapsed()
        );
        Ok(report)
    }

    /// Writes this pack's project file as `<dir>/<PackName>.slsb.json`.
    pub(crate) fn write_slsb_json_to(&self, dir: &Path) -> Result<(), std::io::Error> {
        fs::create_dir_all(dir)?;
        let file = fs::File::create(dir.join(format!("{}.slsb.json", self.fnis_mod_name())))?;
        serde_json::to_writer_pretty(BufWriter::new(file), self)?;
        Ok(())
    }

    pub(crate) fn generate_behaviors(&self, root_dir: &Path) -> Result<(), std::io::Error> {
        match crate::behavior_gen::generate_behaviors_under(root_dir) {
            Ok(paths) => {
                log::info!("Generated {} behavior file(s)", paths.len());
                Ok(())
            }
            Err(e) => Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                e.to_string(),
            )),
        }
    }

    /// Stage into a sibling dir, then move into `root_dir` (keep extras like .hkx).
    pub(crate) fn write_pack_merged<F>(
        &self,
        root_dir: &Path,
        write: F,
    ) -> Result<(), std::io::Error>
    where
        F: FnOnce(&Path) -> Result<(), std::io::Error>,
    {
        let parent = root_dir.parent().unwrap_or_else(|| Path::new("."));
        let name = root_dir.file_name().and_then(|s| s.to_str()).unwrap_or("pack");
        let staging = parent.join(format!(".{name}.slsb-staging-{}", std::process::id()));
        let _ = fs::remove_dir_all(&staging);
        fs::create_dir_all(&staging)?;
        match write(&staging) {
            Ok(()) => {
                let result = timed("Moving files into place", || {
                    move_dir_contents(&staging, root_dir)
                });
                let _ = fs::remove_dir_all(&staging);
                result
            }
            Err(e) => {
                let _ = fs::remove_dir_all(&staging);
                Err(e)
            }
        }
    }
}

/// Merge contents of src directory into dst directory (overwrites files, keeps extras).
pub fn merge_dir_contents(src: &Path, dst: &Path) -> Result<(), std::io::Error> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if file_type.is_dir() {
            merge_dir_contents(&entry.path(), &to)?;
        } else if file_type.is_file() {
            if let Some(parent) = to.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

/// Like [`merge_dir_contents`], but moves the files, so their data is not written a second time.
/// `src` is left partly empty. Anything that cannot be renamed is copied.
fn move_dir_contents(src: &Path, dst: &Path) -> Result<(), std::io::Error> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let to = dst.join(entry.file_name());
        if file_type.is_dir() {
            // A folder that is new to the destination moves in one step.
            if to.exists() || fs::rename(entry.path(), &to).is_err() {
                move_dir_contents(&entry.path(), &to)?;
            }
        } else if file_type.is_file() && fs::rename(entry.path(), &to).is_err() {
            fs::copy(entry.path(), &to)?;
        }
    }
    Ok(())
}

fn timed<T>(step: &str, run: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let result = run();
    log::info!("{step} took {:.1?}", started.elapsed());
    result
}

/// Check if a directory is non-empty.
pub fn dir_nonempty(path: &Path) -> bool {
    path.is_dir() && fs::read_dir(path).map(|mut d| d.next().is_some()).unwrap_or(false)
}
