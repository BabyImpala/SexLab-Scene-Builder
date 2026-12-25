//! What the installed OStim Standalone offers: navigation icons, expression sets, and the
//! animation events the installed mod registers itself.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::export::anim::listed_events;
use super::export::extras::{ICONS, dds_files, find_dirs};
use super::expressions::{ACTIONS_FOLDER, ActionDefs, FOLDER, folder_actions, folder_sets};

const ANIMATIONS: &str = "meshes/actors/character/animations/OStim";

#[derive(Debug, Clone, Default)]
pub struct OstimLibrary {
    /// Icon names with their files.
    pub icons: BTreeMap<String, PathBuf>,
    pub expressions: Vec<String>,
    pub events: HashSet<String>,
    pub expression_actions: Vec<(String, bool)>,
    pub action_defs: ActionDefs,
}

/// Whether `dir` is where OStim Standalone is installed.
pub fn is_install(dir: &Path) -> bool {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.file_name().eq_ignore_ascii_case("OStim.esp"))
}

impl OstimLibrary {
    /// Reads everything from the OStim Standalone install folder, and nothing else.
    pub fn scan(install: Option<&Path>) -> Self {
        let install = install.filter(|dir| is_install(dir));
        let mut icons = BTreeMap::new();
        for dir in install.iter().flat_map(|dir| find_dirs(dir, ICONS)) {
            icons.extend(dds_files(&dir));
        }

        let expression_folders: Vec<PathBuf> =
            install.iter().flat_map(|dir| find_dirs(dir, FOLDER)).collect();
        let expressions = folder_sets(&expression_folders);
        let expression_actions = folder_actions(&expression_folders).into_iter().collect();

        let mut action_defs = ActionDefs::default();
        for dir in install.iter() {
            action_defs.read(&find_dirs(dir, ACTIONS_FOLDER));
        }

        let events = install
            .iter()
            .flat_map(|dir| find_dirs(dir, ANIMATIONS))
            .flat_map(|dir| listed_events(&dir))
            .collect();

        Self {
            icons,
            expressions: expressions.into_iter().collect(),
            events,
            expression_actions,
            action_defs,
        }
    }
}
