//! What the stage editor's OStim fields and Stage ID check offer, read from the project and the
//! installed library.

use scene_builder_core::definitions::NanoID;
use scene_builder_core::project::ostim::expressions::{
    ActionDefs, action_defs, expression_actions, expression_sets,
};
use scene_builder_core::project::ostim::library::OstimLibrary;
use scene_builder_core::project::package::Package;

use crate::stage_editor::state::StageEditorState;

#[derive(Debug, Clone, Default)]
pub(crate) struct OstimStageLists {
    /// Names offered for the expression fields.
    pub(crate) expression_sets: Vec<String>,
    /// Offered for Expression Action.
    pub(crate) expression_actions: Vec<(String, bool)>,
    pub(crate) action_defs: ActionDefs,
    /// OStim ids of the other stages.
    pub(crate) taken_ids: Vec<String>,
}

impl OstimStageLists {
    /// Lists for the editor of stage `editing`.
    pub(crate) fn load(package: &Package, library: &OstimLibrary, editing: &NanoID) -> Self {
        Self {
            expression_sets: expression_sets(package, &library.expressions),
            expression_actions: expression_actions(package, &library.expression_actions),
            action_defs: action_defs(package, &library.action_defs),
            taken_ids: package
                .scenes
                .values()
                .flat_map(|scene| &scene.stages)
                .filter(|stage| &stage.id != editing)
                .filter_map(|stage| stage.ostim_id().map(str::to_string))
                .collect(),
        }
    }
}

impl StageEditorState {
    /// Whether another stage already uses `id`, ignoring case.
    pub(crate) fn is_stage_id_taken(&self, id: &str) -> bool {
        self.ostim.taken_ids.iter().any(|t| t.eq_ignore_ascii_case(id))
    }
}
