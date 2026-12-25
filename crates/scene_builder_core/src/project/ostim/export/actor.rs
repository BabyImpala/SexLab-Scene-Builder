//! `Position` -> OStim actor JSON, starting from the stored `ostim` map.

use serde_json::{Map, Number, Value};

use crate::definitions::{Offset, Sex};
use crate::project::ostim::mapping::race::{actor_type_to_race, race_to_actor_type};
use crate::project::ostim::mapping::sex::{intended_to_sex, sex_to_intended};
use crate::project::package::scene::position::Position;
use crate::project::package::scene::position_info::PositionInfo;

pub fn actor_json(
    position: &Position,
    info: &PositionInfo,
    node_id: &str,
    warnings: &mut Vec<String>,
) -> Map<String, Value> {
    let mut actor = position.ostim.clone();
    set_type(&mut actor, &info.race, node_id, warnings);
    set_sex(&mut actor, &info.sex);
    set_scale(&mut actor, info.scale);
    set_offset(&mut actor, &position.offset);
    set_no_strip(&mut actor, position);
    set_bend(&mut actor, position.slal_opts.schlong);
    set_tags(&mut actor, position);
    set_requirements(&mut actor, position);
    actor
}

/// A strap-on set for SLAL becomes OStim's `penis` requirement.
fn set_requirements(actor: &mut Map<String, Value>, position: &Position) {
    if !position.slal_opts.strap_on {
        return;
    }
    let list = actor
        .entry("requirements")
        .or_insert_with(|| Value::Array(Vec::new()));
    if let Some(list) = list.as_array_mut() {
        if !list.iter().any(|r| r.as_str() == Some("penis")) {
            list.push("penis".into());
        }
    }
}

fn number(value: f32) -> Value {
    value
        .to_string()
        .parse::<f64>()
        .ok()
        .and_then(Number::from_f64)
        .map_or(Value::Null, Value::Number)
}

fn set_type(actor: &mut Map<String, Value>, race: &str, node_id: &str, warnings: &mut Vec<String>) {
    let existing = actor.get("type").and_then(Value::as_str);
    let known = actor_type_to_race(existing);
    if known.as_deref() == Some(race) || (existing.is_some() && known.is_none() && race == "Human")
    {
        return;
    }
    match race_to_actor_type(race) {
        Some(actor_type) => {
            actor.insert("type".into(), actor_type.into());
        }
        None => {
            actor.remove("type");
            warnings.push(format!(
                "{node_id}: no OStim actor type for race {race}, type left out"
            ));
        }
    }
}

fn set_sex(actor: &mut Map<String, Value>, sex: &Sex) {
    let existing = actor.get("intendedSex").and_then(Value::as_str);
    if intended_to_sex(existing) != *sex {
        actor.insert("intendedSex".into(), sex_to_intended(sex).into());
    }
}

fn set_scale(actor: &mut Map<String, Value>, scale: f32) {
    let existing = actor.get("scale").and_then(Value::as_f64).map(|s| s as f32);
    if existing.unwrap_or(1.0) == scale {
        return;
    }
    if scale == 1.0 {
        actor.remove("scale");
    } else {
        actor.insert("scale".into(), number(scale));
    }
}

fn set_offset(actor: &mut Map<String, Value>, offset: &Offset) {
    let mut map = actor
        .get("offset")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for (key, value) in [
        ("x", offset.x),
        ("y", offset.y),
        ("z", offset.z),
        ("r", offset.r),
    ] {
        let existing = map.get(key).and_then(Value::as_f64).map(|v| v as f32);
        if existing.unwrap_or(0.0) == value {
            continue;
        }
        if value == 0.0 {
            map.remove(key);
        } else {
            map.insert(key.into(), number(value));
        }
    }
    if map.is_empty() {
        actor.remove("offset");
    } else {
        actor.insert("offset".into(), Value::Object(map));
    }
}

fn set_no_strip(actor: &mut Map<String, Value>, position: &Position) {
    let wanted = position.strip_data.nothing && !position.strip_data.default;
    let present = actor.get("noStrip").and_then(Value::as_bool) == Some(true);
    match (wanted, present) {
        (true, false) => {
            actor.insert("noStrip".into(), true.into());
        }
        (false, true) => {
            actor.remove("noStrip");
        }
        _ => {}
    }
}

/// A stored `-10` (flaccid) clamps to the same value as `schlong`, so it is kept.
fn set_bend(actor: &mut Map<String, Value>, schlong: i8) {
    let existing = actor
        .get("tngBend")
        .or_else(|| actor.get("sosBend"))
        .and_then(Value::as_i64);
    if existing.map_or(0, |bend| bend.clamp(-9, 9)) == i64::from(schlong) {
        return;
    }
    actor.remove("tngBend");
    actor.remove("sosBend");
    if schlong != 0 {
        actor.insert("sosBend".into(), i64::from(schlong).into());
    }
}

fn set_tags(actor: &mut Map<String, Value>, position: &Position) {
    let mut tags = position.custom_tags();
    let climaxing = |tag: &String| tag.eq_ignore_ascii_case("climaxing");
    if position.climax {
        if !tags.iter().any(climaxing) {
            tags.push("climaxing".into());
        }
    } else {
        tags.retain(|tag| !climaxing(tag));
    }
    if tags.is_empty() {
        // A stored empty list stays as it was.
        let had_tags = actor
            .get("tags")
            .and_then(Value::as_array)
            .is_some_and(|stored| !stored.is_empty());
        if had_tags {
            actor.remove("tags");
        }
    } else {
        actor.insert(
            "tags".into(),
            Value::Array(tags.into_iter().map(Value::String).collect()),
        );
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/export/actor.rs"]
mod tests;
