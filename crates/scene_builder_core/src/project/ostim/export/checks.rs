//! Warnings for navigations OStim would drop or question, and for targets that do not exist.

use std::collections::HashMap;

use serde_json::Value;

use super::nodes::Navigations;
use crate::definitions::NanoID;
use crate::project::ostim::expressions::expression_sets;
use crate::project::package::Package;
use crate::project::package::scene::Scene;
use crate::project::package::scene::stage::Stage;

pub fn check_links(
    package: &Package,
    navs: &Navigations,
    ids: &HashMap<NanoID, String>,
    warnings: &mut Vec<String>,
) {
    let mut by_id: HashMap<String, (&Scene, &Stage)> = HashMap::new();
    let mut by_stage: HashMap<&NanoID, (&Scene, &Stage)> = HashMap::new();
    for scene in package.scenes.values() {
        for stage in &scene.stages {
            by_stage.insert(&stage.id, (scene, stage));
            if let Some(id) = ids.get(&stage.id) {
                by_id.insert(id.to_ascii_lowercase(), (scene, stage));
            }
        }
    }

    // Ids outside the project (mostly vanilla OStim nodes) cannot be compared.
    for (stage, entries) in navs.outgoing.iter().chain(&navs.incoming) {
        let Some(&here) = by_stage.get(stage) else {
            continue;
        };
        for entry in entries {
            let Some(&there) = by_id.get(&entry.value.to_ascii_lowercase()) else {
                continue;
            };
            let pair = format!("{} and {}", here.1.name, there.1.name);
            if here.1.positions.len() != there.1.positions.len() {
                warnings.push(format!(
                    "{pair}: actor counts differ, OStim drops the navigation"
                ));
            } else if furniture(here.0) != furniture(there.0) {
                warnings.push(format!(
                    "{pair}: furniture differs, OStim drops the navigation if the types are unrelated"
                ));
            } else if races(here.0) != races(there.0) {
                warnings.push(format!("{pair}: actor types differ"));
            }
        }
    }

    for scene in package.scenes.values() {
        for stage in &scene.stages {
            let targets = stage
                .positions
                .iter()
                .filter_map(|p| p.ostim.get("autoTransitions").and_then(Value::as_object))
                .flat_map(|autos| autos.values().filter_map(Value::as_str));
            for target in targets {
                let lower = target.to_ascii_lowercase();
                if !by_id.contains_key(&lower) && !lower.starts_with("ostim") {
                    warnings.push(format!(
                        "{}: auto transition to unknown node {target}",
                        stage.name
                    ));
                }
            }
        }
    }
}

/// Expression names that neither the pack nor OStim defines. Another installed mod may.
pub fn check_expressions(package: &Package, installed: &[String], warnings: &mut Vec<String>) {
    let sets = expression_sets(package, installed);
    for scene in package.scenes.values() {
        for stage in &scene.stages {
            for position in &stage.positions {
                for key in ["expressionOverride", "underlyingExpression"] {
                    let Some(name) = position.ostim.get(key).and_then(Value::as_str) else {
                        continue;
                    };
                    // OStim lowercases set names when it parses them, so compare the same way.
                    let lowered = name.to_ascii_lowercase();
                    if !name.is_empty() && !sets.iter().any(|set| *set == lowered) {
                        warnings.push(format!(
                            "{}: {key} \"{name}\" is not an expression set of this pack or OStim",
                            stage.name
                        ));
                    }
                }
            }
        }
    }
}

fn furniture(scene: &Scene) -> Vec<&String> {
    let mut types: Vec<&String> = scene.furniture.furni_types.iter().collect();
    types.sort();
    types
}

fn races(scene: &Scene) -> Vec<&str> {
    scene.positions.iter().map(|p| p.race.as_str()).collect()
}
