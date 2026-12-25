//! Copies HKX files under the names the target format expects.

use std::path::{Path, PathBuf};
use std::{fs, io};

#[cfg(test)]
use crate::behavior_gen::hkx::copy::copy_files;
use crate::behavior_gen::hkx::index::HkxIndex;

pub struct HkxCopy {
    /// Source stems, tried in order.
    pub sources: Vec<String>,
    /// Destination stem.
    pub target: String,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct HkxCopyReport {
    pub copied: usize,
    /// Targets with no source file.
    pub missing: Vec<String>,
    /// Targets copied from a source name other than their own: `target <- source`.
    pub fallbacks: Vec<String>,
}

#[cfg(test)]
pub fn copy_hkx(
    index: &HkxIndex,
    dest_dir: &Path,
    copies: &[HkxCopy],
) -> io::Result<HkxCopyReport> {
    let mut jobs = Vec::new();
    let report = plan_hkx(index, dest_dir, copies, &mut jobs)?;
    copy_files(&jobs)?;
    Ok(report)
}

/// Queues the copies in `jobs` instead of copying.
pub fn plan_hkx(
    index: &HkxIndex,
    dest_dir: &Path,
    copies: &[HkxCopy],
    jobs: &mut Vec<(PathBuf, PathBuf)>,
) -> io::Result<HkxCopyReport> {
    fs::create_dir_all(dest_dir)?;
    let mut report = HkxCopyReport::default();
    for copy in copies {
        let found = copy
            .sources
            .iter()
            .enumerate()
            .find_map(|(i, stem)| index.lookup(stem).map(|source| (i, source)));
        let Some((position, source)) = found else {
            report.missing.push(copy.target.clone());
            continue;
        };
        if position > 0 {
            report
                .fallbacks
                .push(format!("{} <- {}", copy.target, copy.sources[position]));
        }
        let dest = dest_dir.join(format!("{}.hkx", copy.target));
        // Copying a file onto itself would truncate it.
        if dest.exists() && source.canonicalize()? == dest.canonicalize()? {
            continue;
        }
        jobs.push((source, dest));
        report.copied += 1;
    }
    Ok(report)
}

#[cfg(test)]
#[path = "../../../tests/unit/project/ostim/hkx_copy.rs"]
mod tests;
