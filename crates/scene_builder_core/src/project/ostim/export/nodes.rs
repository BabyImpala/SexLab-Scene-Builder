//! Stage -> OStim node JSON. The stored node data is the base. Navigations are rebuilt from each
//! stage's `nav` and `links`, and actors from the positions.

use std::collections::HashMap;

use serde_json::{Map, Value};

use super::actor::actor_json;
use crate::definitions::NanoID;
use crate::definitions::tags::contains_tag;
use crate::project::ostim::events::animation_base;
use crate::project::ostim::import::stage::{BUTTON_KEYS, timer_ms};
use crate::project::ostim::mapping::furniture::{furni_types_to_ostim, ostim_to_furni_types};
use crate::project::ostim::nav::{DeclaredBy, Direction, LinkEnd, StageNav};
use crate::project::package::Package;
use crate::project::package::scene::Scene;
use crate::project::package::scene::stage::Stage;

/// A stage made in the app has no source file (`path`). Navigation edits can put data in its `ostim` map,
/// so an empty map no longer means "made in the app".
pub fn is_built(stage: &Stage) -> bool {
    !stage.ostim.contains_key("path")
}

/// Keys that exist only inside the project and never go into a node file.
const PROJECT_KEYS: [&str; 5] = ["id", "path", "external", "nav", "links"];

/// One navigation as written in a node file: its `origin` or `destination`, plus the button's keys.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// `"origin"` or `"destination"`.
    pub key: &'static str,
    pub value: String,
    pub meta: Map<String, Value>,
}

impl Entry {
    fn json(&self) -> Map<String, Value> {
        let mut data = self.meta.clone();
        data.insert(self.key.into(), self.value.clone().into());
        data
    }
}

/// Navigations per stage. `outgoing` go in the stage's own node file. `incoming` go in the node
/// file of the stage they lead to.
#[derive(Debug, Default)]
pub struct Navigations {
    pub outgoing: HashMap<NanoID, Vec<Entry>>,
    pub incoming: HashMap<NanoID, Vec<Entry>>,
    /// A transition's destination as drawn in the graph, when exactly one link leaves it.
    pub destination: HashMap<NanoID, String>,
}

/// Rebuilds the navigations of every stage. Links inside a scene follow the graph (`scene.graph`),
/// so links added or removed in the editor are reflected. Button data stored on a link is kept.
/// Links to other scenes come from the stored `links`.
pub fn navigations(
    package: &Package,
    ids: &HashMap<NanoID, String>,
    warnings: &mut Vec<String>,
) -> serde_json::Result<Navigations> {
    let mut navs = Navigations::default();
    for scene in package.scenes.values() {
        for stage in &scene.stages {
            let nav = StageNav::read(&stage.ostim)?;
            let Some(from) = ids.get(&stage.id).cloned() else {
                continue;
            };
            let drawn: &[NanoID] = scene
                .graph
                .get(&stage.id)
                .map_or(&[][..], |node| node.dest.as_slice());
            let transition = stage
                .ostim
                .get("destination")
                .and_then(Value::as_str)
                .is_some_and(|d| !d.is_empty());

            if transition {
                if drawn.len() > 1 {
                    warnings.push(format!(
                        "{from}: a transition has one destination, the extra graph links are left out"
                    ));
                }
                if let [only] = drawn {
                    if let Some(to) = ids.get(only) {
                        navs.destination.insert(stage.id.clone(), to.clone());
                    }
                }
            } else {
                // A link drawn in the graph with no stored button gets a plain navigation.
                for target in drawn {
                    let Some(to) = ids.get(target) else {
                        warnings.push(format!(
                            "{from}: graph link to a stage not in the project left out"
                        ));
                        continue;
                    };
                    // A link that only draws an auto transition has no button either.
                    let stored = nav
                        .nav
                        .get(target)
                        .is_some_and(|link| !link.buttons.is_empty() || !link.auto.is_empty());
                    if !stored {
                        navs.outgoing.entry(stage.id.clone()).or_default().push(Entry {
                            key: "destination",
                            value: to.clone(),
                            // OStim fills in the label and icon itself.
                            meta: Map::new(),
                        });
                    }
                }
            }

            // Stored buttons are kept only while their link is still drawn in the graph.
            for (target, link) in &nav.nav {
                if !drawn.contains(target) {
                    continue;
                }
                for button in &link.buttons {
                    let Some(to) = ids.get(target) else {
                        continue;
                    };
                    let meta = button.meta.clone();
                    match button.declared_by {
                        DeclaredBy::Own => {
                            navs.outgoing.entry(stage.id.clone()).or_default().push(Entry {
                                key: "destination",
                                value: to.clone(),
                                meta,
                            })
                        }
                        DeclaredBy::Origin => {
                            navs.incoming.entry(target.clone()).or_default().push(Entry {
                                key: "origin",
                                value: from.clone(),
                                meta,
                            })
                        }
                    }
                }
            }

            for link in &nav.links {
                let other = match &link.end {
                    LinkEnd::Stage(id) => ids.get(id).cloned(),
                    LinkEnd::Ostim(id) => Some(id.clone()),
                };
                let Some(other) = other else {
                    warnings.push(format!("{from}: link to a removed stage left out"));
                    continue;
                };
                let meta = link.button.meta.clone();
                match (link.direction, link.button.declared_by, &link.end) {
                    // Leaves this stage, in its own file.
                    (Direction::Out, DeclaredBy::Own, _) => {
                        navs.outgoing.entry(stage.id.clone()).or_default().push(Entry {
                            key: "destination",
                            value: other,
                            meta,
                        })
                    }
                    // Declared in the file of the stage it leads to, with this stage as origin.
                    (Direction::Out, DeclaredBy::Origin, LinkEnd::Stage(target)) => {
                        navs.incoming.entry(target.clone()).or_default().push(Entry {
                            key: "origin",
                            value: from.clone(),
                            meta,
                        })
                    }
                    // Enters this stage from outside the project, declared in this stage's file.
                    (Direction::In, ..) => {
                        navs.incoming.entry(stage.id.clone()).or_default().push(Entry {
                            key: "origin",
                            value: other,
                            meta,
                        })
                    }
                    (Direction::Out, DeclaredBy::Origin, LinkEnd::Ostim(_)) => {
                        warnings.push(format!(
                            "{from}: navigation from outside the project has no stage to attach to"
                        ))
                    }
                }
            }
        }

        // Entry nodes: each one navigates to the scene's first stage.
        for origin in entry_nodes(scene) {
            let entries = navs.incoming.entry(scene.root.clone()).or_default();
            if !entries.iter().any(|e| e.value.eq_ignore_ascii_case(&origin)) {
                entries.push(Entry {
                    key: "origin",
                    value: origin,
                    meta: Map::new(),
                });
            }
        }
    }
    Ok(navs)
}

/// The OStim node ids the author chose to lead into `scene`.
pub fn entry_nodes(scene: &Scene) -> Vec<String> {
    scene
        .ostim
        .get("entry_nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .collect()
}

/// Node data for a stage that was not imported, built from the project the way import reads it back:
/// the modpack and speeds (the animation comes from the first position's event), and the
/// scene's furniture and offset. Tags are added by `node_json`.
fn built_data(scene: &Scene, stage: &Stage, modpack: &str) -> Map<String, Value> {
    let mut data = Map::new();
    if !modpack.is_empty() {
        data.insert("modpack".into(), modpack.into());
    }
    let animation = stage
        .positions
        .first()
        .and_then(|p| p.event.first())
        .and_then(|event| animation_base(event));
    if let Some(animation) = animation {
        let mut speed = Map::new();
        speed.insert("animation".into(), animation.into());
        speed.insert("playbackSpeed".into(), Value::from(1.0));
        speed.insert("displaySpeed".into(), Value::from(1.0));
        data.insert("speeds".into(), Value::Array(vec![Value::Object(speed)]));
    }
    if let Some(furniture) = furni_types_to_ostim(&scene.furniture.furni_types) {
        data.insert("furniture".into(), furniture.into());
    }
    let off = &scene.furniture.offset;
    if off.x != 0.0 || off.y != 0.0 || off.z != 0.0 || off.r != 0.0 {
        let mut offset = Map::new();
        for (key, value) in [("x", off.x), ("y", off.y), ("z", off.z), ("r", off.r)] {
            offset.insert(key.into(), Value::from(value));
        }
        data.insert("offset".into(), Value::Object(offset));
    }
    data
}

/// Keys every node file lists first, in this order. The others follow by name.
const KEY_ORDER: [&str; 17] = [
    "name",
    "modpack",
    "length",
    "type",
    "animation",
    "playbackSpeed",
    "displaySpeed",
    "origin",
    "destination",
    "description",
    "icon",
    "priority",
    "noWarnings",
    "speeds",
    "navigations",
    "tags",
    "actors",
];

fn order_keys(value: &mut Value) {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = std::mem::take(map).into_iter().collect();
            entries.sort_by_cached_key(|(key, _)| {
                let rank = KEY_ORDER.iter().position(|k| *k == key.as_str());
                (rank.unwrap_or(KEY_ORDER.len()), key.clone())
            });
            for (key, mut value) in entries {
                order_keys(&mut value);
                map.insert(key, value);
            }
        }
        Value::Array(items) => items.iter_mut().for_each(order_keys),
        _ => {}
    }
}

/// Ascending priority, then the node ids without case.
fn sort_navigations(entries: &mut [Value]) {
    entries.sort_by_cached_key(|entry| {
        let id = |key: &str| {
            let id = entry.get(key).and_then(Value::as_str).unwrap_or_default();
            id.to_ascii_lowercase()
        };
        let priority = entry.get("priority").and_then(Value::as_i64).unwrap_or(0);
        (priority, id("destination"), id("origin"), entry.to_string())
    });
}

/// The actions export writes for a stage.
pub fn stage_actions(stage: &Stage) -> Vec<Value> {
    stage
        .ostim
        .get("actions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

/// Replaces an imported node's furniture when the scene's furniture was changed in the app.
/// Unchanged, the stored type stays, including types the project has no equivalent for.
fn update_furniture(data: &mut Map<String, Value>, furni_types: &[String]) {
    let stored = data.get("furniture").and_then(Value::as_str).unwrap_or_default();
    let mut before = ostim_to_furni_types(stored);
    let mut now = furni_types.to_vec();
    before.sort();
    now.sort();
    if now.is_empty() || before == now {
        return;
    }
    match furni_types_to_ostim(&now) {
        Some(furniture) => data.insert("furniture".into(), furniture.into()),
        None => data.remove("furniture"),
    };
}

/// The node JSON for one stage: stored data (or data built for a new stage), with navigations,
/// actors and tags taken from the project.
pub fn node_json(
    scene: &Scene,
    stage: &Stage,
    id: &str,
    modpack: &str,
    navs: &Navigations,
    warnings: &mut Vec<String>,
) -> Map<String, Value> {
    let mut data = if is_built(stage) {
        // What was set in the app (OStim card, link editor) goes over the built values.
        let mut data = built_data(scene, stage, modpack);
        data.extend(stage.ostim.clone());
        data
    } else {
        let mut data = stage.ostim.clone();
        update_furniture(&mut data, &scene.furniture.furni_types);
        data
    };
    // `length` is the animation's duration in seconds, and always matches Fixed Length (off is 0).
    // Sequences and thread starts read it. An imported value that still matches is left as written.
    let stored_length = data.get("length").and_then(Value::as_f64).unwrap_or(0.0);
    let changed = timer_ms(stored_length) != stage.extra.fixed_len;
    if changed {
        let seconds = f64::from(stage.extra.fixed_len) / 1000.0;
        data.insert("length".into(), Value::from(seconds));
    } else if is_built(stage) {
        data.entry("length").or_insert(Value::from(0.0));
    }
    if stage.extra.fixed_len > 0.0 {
        if is_built(stage) || changed {
            data.insert("noRandomSelection".into(), true.into());
        }
    } else if is_built(stage) {
        data.remove("noRandomSelection");
    }
    for key in PROJECT_KEYS {
        data.remove(key);
    }
    if stage.ostim.contains_key("name") || stage.name != id {
        data.insert("name".into(), stage.name.clone().into());
    }
    let mut tags: Vec<String> = scene.tags.clone();
    for tag in &stage.tags {
        if !contains_tag(&tags, tag) {
            tags.push(tag.clone());
        }
    }
    // Import moves tags shared by all stages to the scene, so the node's own order is restored.
    let stored_tags = stage.ostim.get("tags").and_then(Value::as_array);
    tags.sort_by_key(|tag| {
        stored_tags
            .and_then(|stored| {
                stored
                    .iter()
                    .position(|s| s.as_str().is_some_and(|s| s.eq_ignore_ascii_case(tag)))
            })
            .unwrap_or(usize::MAX)
    });
    // A stage built in the app has no stored tags, so the node's climax tag follows its positions.
    if is_built(stage)
        && stage.positions.iter().any(|p| p.climax)
        && !tags.iter().any(|t| t.eq_ignore_ascii_case("climax"))
    {
        tags.push("climax".into());
    }
    if !tags.is_empty() {
        data.insert(
            "tags".into(),
            Value::Array(tags.into_iter().map(Value::String).collect()),
        );
    }
    let actors: Vec<Value> = stage
        .positions
        .iter()
        .map(|position| {
            let info = position.extract_position_info();
            Value::Object(actor_json(position, &info, id, warnings))
        })
        .collect();
    data.insert("actors".into(), Value::Array(actors));

    let outgoing = navs.outgoing.get(&stage.id).map_or(&[][..], Vec::as_slice);
    let incoming = navs.incoming.get(&stage.id).map_or(&[][..], Vec::as_slice);
    let transition = data
        .get("destination")
        .and_then(Value::as_str)
        .is_some_and(|d| !d.is_empty());

    if transition {
        // A transition keeps its navigations as stored. Its destination follows the graph, and its
        // origin comes from the stage before it, along with that button's keys.
        if let Some(dest) = navs.destination.get(&stage.id) {
            data.insert("destination".into(), dest.clone().into());
        }
        if let Some(entry) = incoming.first() {
            if incoming.len() > 1 {
                warnings.push(format!(
                    "{id}: transition has more than one origin, keeping the first"
                ));
            }
            data.remove("origin");
            for key in BUTTON_KEYS {
                data.remove(key);
            }
            data.extend(entry.json());
        }
    } else {
        let mut entries: Vec<Value> = outgoing
            .iter()
            .chain(incoming)
            .map(|entry| Value::Object(entry.json()))
            .collect();
        if entries.is_empty() {
            data.remove("navigations");
        } else {
            sort_navigations(&mut entries);
            data.insert("navigations".into(), Value::Array(entries));
        }
    }
    let mut data = Value::Object(data);
    order_keys(&mut data);
    match data {
        Value::Object(data) => data,
        _ => Map::new(),
    }
}

/// What a node file lacks that OStim needs: a name, speeds with animations, actors, and a
/// destination on a transition.
pub fn node_problems(node: &Map<String, Value>) -> Vec<&'static str> {
    let mut problems = Vec::new();
    if node.get("name").and_then(Value::as_str).is_none() {
        problems.push("has no name");
    }
    let animated = node.get("speeds").and_then(Value::as_array).is_some_and(|speeds| {
        !speeds.is_empty()
            && speeds.iter().all(|s| {
                s.get("animation")
                    .and_then(Value::as_str)
                    .is_some_and(|a| !a.is_empty())
            })
    });
    if !animated {
        problems.push("has no speeds with an animation");
    }
    if !node
        .get("actors")
        .and_then(Value::as_array)
        .is_some_and(|a| !a.is_empty())
    {
        problems.push("has no actors");
    }
    let tagged = node
        .get("tags")
        .and_then(Value::as_array)
        .is_some_and(|tags| tags.iter().any(|t| t.as_str() == Some("transition")));
    let has_destination = node
        .get("destination")
        .and_then(Value::as_str)
        .is_some_and(|d| !d.is_empty());
    let mut seen = Vec::new();
    for entry in node
        .get("navigations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let end = |key| entry.get(key).and_then(Value::as_str).map(str::to_ascii_lowercase);
        let pair = (end("origin"), end("destination"));
        if seen.contains(&pair) {
            problems.push("lists the same navigation twice, OStim keeps the first");
            break;
        }
        seen.push(pair);
    }
    if tagged && !has_destination {
        problems.push("is a transition without a destination");
    }
    problems
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/export/nodes.rs"]
mod tests;
