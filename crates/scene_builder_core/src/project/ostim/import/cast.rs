//! One actor -> sex, race key and scale.

use serde_json::{Map, Value};

use crate::project::ostim::mapping::race::actor_type_to_race;
use crate::project::ostim::mapping::sex::intended_to_sex;
use crate::project::package::scene::position_info::PositionInfo;

pub fn position_info(
    actor: &Map<String, Value>,
    node_id: &str,
    warnings: &mut Vec<String>,
) -> PositionInfo {
    let sex = intended_to_sex(actor.get("intendedSex").and_then(Value::as_str));
    let actor_type = actor.get("type").and_then(Value::as_str);
    let race = actor_type_to_race(actor_type).unwrap_or_else(|| {
        warnings.push(format!(
            "{node_id}: unknown actor type {}, imported as Human",
            actor_type.unwrap_or_default()
        ));
        "Human".into()
    });
    PositionInfo {
        sex,
        race,
        scale: actor.get("scale").and_then(Value::as_f64).unwrap_or(1.0) as f32,
        ..Default::default()
    }
}
