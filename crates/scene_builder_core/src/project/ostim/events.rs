//! OStim animation event and id naming.

use crate::project::fnis::write::{sanitize_anim_id, strip_actor_stage_suffix};

/// `{animation}_{index}`, where the index is the actor's `animationIndex`.
pub fn actor_event(animation: &str, index: usize) -> String {
    format!("{animation}_{index}")
}

pub fn strip_actor_index(event: &str) -> Option<(&str, usize)> {
    let (base, index) = event.rsplit_once('_')?;
    if base.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((base, index.parse().ok()?))
}

/// Base name of a SexLab `_A#_S#` or OStim `_#` event.
pub fn animation_base(event: &str) -> Option<String> {
    strip_actor_stage_suffix(event)
        .or_else(|| strip_actor_index(event).map(|(base, _)| base.to_string()))
}

pub fn ostim_id(name: &str, fallback: &str) -> String {
    sanitize_anim_id(name, fallback)
}

#[cfg(test)]
#[path = "../../../tests/unit/project/ostim/events.rs"]
mod tests;
