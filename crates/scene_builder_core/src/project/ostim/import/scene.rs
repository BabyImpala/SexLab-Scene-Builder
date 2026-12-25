//! A group of nodes -> `Scene`, without links.

use std::path::Path;

use serde_json::Value;

use super::parse::ParsedNode;
use super::stage::stage;
use crate::definitions::{FurnitureData, NanoID, Node};
use crate::project::ostim::mapping::furniture::ostim_to_furni_types;
use crate::project::package::scene::Scene;

/// `ids` holds one stage id per node.
pub fn scene(group: &[ParsedNode], ids: &[NanoID], warnings: &mut Vec<String>) -> Scene {
    let mut scene = Scene::default();
    for (node, id) in group.iter().zip(ids) {
        scene.graph.insert(id.clone(), Node::default());
        scene.stages.push(stage(node, id.clone(), warnings));
    }
    let Some(first) = group.first() else {
        return scene;
    };

    let folder = first
        .path
        .parent()
        .and_then(|p| p.file_name())
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    scene.ostim.insert("folder".into(), folder.clone().into());
    let option = first.option.to_string_lossy().into_owned();
    if !option.is_empty() {
        scene.ostim.insert("option".into(), option.into());
    }
    let key = first.json.get("name").and_then(Value::as_str).unwrap_or_default();
    scene.name = readable_name(key, &first.path, &folder);

    let furniture = first.json.get("furniture").and_then(Value::as_str);
    scene.furniture = FurnitureData {
        furni_types: ostim_to_furni_types(furniture.unwrap_or_default()),
        ..Default::default()
    };
    scene.positions = scene.stages[0]
        .positions
        .iter()
        .map(|p| p.extract_position_info())
        .collect();
    scene.promote_universal_stage_tags();
    scene
}

fn readable_name(key: &str, path: &Path, folder: &str) -> String {
    let raw = if key.is_empty() {
        path.file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default()
    } else {
        key.to_string()
    };
    if raw.is_empty() {
        folder.to_string()
    } else {
        raw
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/import/scene.rs"]
mod tests;
