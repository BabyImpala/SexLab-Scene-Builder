//! One actor of a node -> `Position`.

use serde_json::{Map, Value};

use crate::definitions::{Offset, Stripping};
use crate::project::ostim::events::actor_event;
use crate::project::package::scene::position::Position;
use crate::project::package::scene::position_info::PositionInfo;

pub fn position(
    actor: &Map<String, Value>,
    slot: usize,
    info: &PositionInfo,
    animation: Option<&str>,
) -> Position {
    let mut position = Position::new(None);
    position.sex = info.sex.clone();
    position.race = info.race.clone();
    position.scale = info.scale;

    if let Some(animation) = animation {
        let index = actor
            .get("animationIndex")
            .and_then(Value::as_u64)
            .map_or(slot, |i| i as usize);
        // Only the first speed: further events would play as a sequence in SexLab.
        position.event = vec![actor_event(animation, index)];
    }
    if let Some(offset) = actor.get("offset").and_then(Value::as_object) {
        let axis = |key: &str| offset.get(key).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        position.offset = Offset {
            x: axis("x"),
            y: axis("y"),
            z: axis("z"),
            r: axis("r"),
        };
    }
    if actor.get("noStrip").and_then(Value::as_bool) == Some(true) {
        position.strip_data = Stripping {
            default: false,
            nothing: true,
            ..Default::default()
        };
    }
    let sos_bend = actor.get("tngBend").or_else(|| actor.get("sosBend"));
    if let Some(bend) = sos_bend.and_then(Value::as_i64) {
        position.slal_opts.schlong = bend.clamp(-9, 9) as i8;
    }

    let actor_tags = actor.get("tags").and_then(Value::as_array);
    for tag in actor_tags.into_iter().flatten().filter_map(Value::as_str) {
        position.climax |= tag.eq_ignore_ascii_case("climaxing");
        position.add_custom_tag(tag);
    }
    position.ostim = actor.clone();
    position
}
