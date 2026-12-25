//! One node -> `Stage`.

use serde_json::{Map, Value};

use super::cast::position_info;
use super::parse::ParsedNode;
use super::position::position;
use crate::definitions::NanoID;
use crate::definitions::tags::{contains_tag, reject_if_reserved};
use crate::project::ostim::expressions::ActionDefs;
use crate::project::ostim::mapping::action::sync_action_tags;
use crate::project::package::scene::stage::{Extra, Stage};

/// Node keys that move into the navigation button of a transition's `origin`.
pub(crate) const BUTTON_KEYS: [&str; 5] =
    ["priority", "description", "icon", "border", "noWarnings"];

pub(super) fn destination(node: &ParsedNode) -> Option<&str> {
    node.json
        .get("destination")
        .and_then(Value::as_str)
        .filter(|d| !d.is_empty())
}

/// A node's `length` in seconds as a stage timer in milliseconds.
pub(crate) fn timer_ms(length: f64) -> f32 {
    if length > 0.0 {
        (length * 1000.0).max(1.0) as f32
    } else {
        0.0
    }
}

pub fn stage(node: &ParsedNode, id: NanoID, warnings: &mut Vec<String>) -> Stage {
    let name = node
        .json
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or(&node.id)
        .to_string();
    let animation = node
        .json
        .get("speeds")
        .and_then(|speeds| speeds.get(0))
        .and_then(|speed| speed.get("animation"))
        .and_then(Value::as_str);

    let positions = node
        .actors()
        .enumerate()
        .map(|(slot, actor)| {
            let info = position_info(actor, &node.id, warnings);
            position(actor, slot, &info, animation)
        })
        .collect();

    let mut tags: Vec<String> = Vec::new();
    let node_tags = node.json.get("tags").and_then(Value::as_array);
    for tag in node_tags.into_iter().flatten().filter_map(Value::as_str) {
        if reject_if_reserved(tag).is_ok() && !contains_tag(&tags, tag) {
            tags.push(tag.to_string());
        }
    }

    let transition = destination(node).is_some();
    let length = node.json.get("length").and_then(Value::as_f64).unwrap_or(0.0);
    let mut ostim = node_data(node, transition);
    if animation.is_none() {
        ostim.insert("external".into(), true.into());
        warnings.push(format!("{}: no animation", node.id));
    }

    let mut stage = Stage {
        id,
        positions,
        tags,
        extra: Extra {
            // Milliseconds. Loops bring their length over too, so it shows and can be edited.
            fixed_len: timer_ms(length),
            nav_text: name.clone(),
            sound: String::new(),
        },
        name,
        ostim,
    };
    stage.set_stage_id(&node.id);
    let actions = stage.ostim.get("actions").and_then(Value::as_array);
    let actions = actions.cloned().unwrap_or_default();
    sync_action_tags(&mut stage.positions, &[], &actions, &ActionDefs::default());
    stage
}

/// The node minus what positions and navigation data hold.
fn node_data(node: &ParsedNode, transition: bool) -> Map<String, Value> {
    let mut data = node.json.clone();
    data.remove("actors");
    // OStim ignores a transition's navigations, so they stay here verbatim.
    if !transition {
        data.remove("navigations");
    } else if data.remove("origin").is_some() {
        for key in BUTTON_KEYS {
            data.remove(key);
        }
    }
    data.insert("id".into(), node.id.clone().into());
    data.insert("path".into(), node.rel.clone().into());
    data
}
