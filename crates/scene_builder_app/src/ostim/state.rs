//! OStim state held by the app.

use std::path::PathBuf;

use scene_builder_core::project::ostim::library::OstimLibrary;

use super::icon_cache::IconCache;
use super::setup::scan_ostim_library;
use crate::config::prefs::Prefs;

/// The packs found by a folder import.
#[derive(Debug, Clone, Default)]
pub(crate) struct OstimPacks {
    /// Folders and name of each pack.
    pub(crate) candidates: Vec<(Vec<PathBuf>, String)>,
    /// Index into `candidates` of the currently loaded pack.
    pub(crate) current: usize,
}

pub(crate) struct OstimState {
    /// Scanned from the OStim folders of the preferences.
    pub(crate) library: OstimLibrary,
    pub(crate) icons: IconCache,
    pub(crate) packs: OstimPacks,
}

impl OstimState {
    pub(crate) fn new(prefs: &Prefs) -> Self {
        Self {
            library: scan_ostim_library(prefs),
            icons: IconCache::default(),
            packs: OstimPacks::default(),
        }
    }
}
