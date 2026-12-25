use serde_json::json;

use super::*;
use crate::project::ostim::import::cast::position_info;
use crate::project::ostim::import::position::position;

fn source(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

#[test]
fn unchanged_import_reproduces_the_source_actor() {
    let actor = source(json!({
        "type": "Dragonpriest",
        "intendedSex": "FEMALE",
        "scale": 0.9,
        "offset": {"y": 1.5},
        "sosBend": -10,
        "noStrip": true,
        "tags": ["standing", "Climaxing"],
        "feetOnGrouond": true,
        "lookup": 1,
        "requirements": ["penis"]
    }));
    let mut warnings = Vec::new();
    let info = position_info(&actor, "node", &mut warnings);
    let position = position(&actor, 0, &info, None);

    let exported = actor_json(&position, &info, "node", &mut warnings);

    assert_eq!(exported, actor);
    assert!(warnings.is_empty());
}

#[test]
fn edited_fields_are_written() {
    let mut position = Position::new(None);
    position.offset.x = 2.0;
    position.slal_opts.schlong = 3;
    position.strip_data.default = false;
    position.strip_data.nothing = true;
    position.climax = true;
    position.add_custom_tag("lyingback");
    let info = PositionInfo {
        sex: Sex::male(),
        race: "Ice Wraith".into(),
        scale: 0.9,
        ..Default::default()
    };

    let exported = actor_json(&position, &info, "node", &mut Vec::new());

    assert_eq!(
        Value::Object(exported),
        json!({
            "type": "icewraith",
            "intendedSex": "male",
            "scale": 0.9,
            "offset": {"x": 2.0},
            "sosBend": 3,
            "noStrip": true,
            "tags": ["lyingback", "climaxing"]
        })
    );
}

#[test]
fn defaults_write_nothing() {
    let position = Position::new(None);
    let info = PositionInfo {
        sex: Sex::all(),
        race: "Human".into(),
        scale: 1.0,
        ..Default::default()
    };

    assert!(actor_json(&position, &info, "node", &mut Vec::new()).is_empty());
}

#[test]
fn race_without_ostim_type_warns() {
    let mut position = Position::new(None);
    position.ostim = source(json!({"type": "npc"}));
    let info = PositionInfo {
        sex: Sex::all(),
        race: "Wolf".into(),
        scale: 1.0,
        ..Default::default()
    };
    let mut warnings = Vec::new();

    let exported = actor_json(&position, &info, "node", &mut warnings);

    assert!(!exported.contains_key("type"));
    assert_eq!(warnings.len(), 1);
}
