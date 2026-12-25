use scene_builder_core::project::ostim::events::animation_base;
use serde_json::Value;

use crate::stage_editor::state::StageEditorState;

impl StageEditorState {
    /// Names every speed step from the first position's event: the base name, or `base_S<n>` when
    /// there is more than one step. Shipped OStim scenes use the same pattern. Runs only when the
    /// stage already has a speed list, so stages without one keep the export's default.
    pub(crate) fn sync_speed_names(&mut self) {
        let Some(speeds) = self.draft.ostim.get("speeds").and_then(Value::as_array).cloned() else {
            return;
        };
        let base = self
            .draft
            .positions
            .first()
            .and_then(|p| p.event.first())
            .map(|e| e.trim())
            .filter(|e| !e.is_empty())
            .map(step_base);
        let count = speeds.len();
        let named: Vec<Value> = speeds
            .into_iter()
            .enumerate()
            .map(|(index, speed)| {
                let mut step = speed.as_object().cloned().unwrap_or_default();
                match &base {
                    Some(base) if count == 1 => {
                        step.insert("animation".into(), base.clone().into());
                    }
                    Some(base) => {
                        step.insert("animation".into(), format!("{base}_S{}", index + 1).into());
                    }
                    None => {
                        step.remove("animation");
                    }
                }
                Value::Object(step)
            })
            .collect();
        let value = Value::Array(named);
        if self.draft.ostim.get("speeds") != Some(&value) {
            self.draft.ostim.insert("speeds".into(), value);
        }
    }
}

/// The animation base an event belongs to: `Foo_S2_0` and `Foo_A1_S1` both give `Foo`.
fn step_base(event: &str) -> String {
    let base = animation_base(event).unwrap_or_else(|| event.to_string());
    match base.rsplit_once("_S") {
        Some((head, digits))
            if !head.is_empty()
                && !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit()) =>
        {
            head.to_string()
        }
        _ => base,
    }
}
