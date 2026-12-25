//! Navigations, transitions and auto transitions -> graph links and cross-scene links.

use std::collections::HashMap;

use serde_json::{Map, Value};

use super::parse::ParsedNode;
use super::stage::{BUTTON_KEYS, destination};
use crate::definitions::NanoID;
use crate::project::ostim::nav::{
    AutoTransition, Button, DeclaredBy, Direction, ExternalLink, LinkEnd, StageNav,
    looks_like_return,
};
use crate::project::package::scene::Scene;

struct Graph<'a> {
    scenes: &'a mut [Scene],
    /// Lowercase OStim id -> (scene index, stage id).
    index: HashMap<String, (usize, NanoID)>,
    navs: HashMap<NanoID, StageNav>,
    /// Stage -> the best description among the navigations leading to it, with its rank:
    /// not a return first, then priority.
    labels: HashMap<NanoID, ((bool, i64), String)>,
}

impl Graph<'_> {
    fn find(&self, id: &str) -> Option<(usize, NanoID)> {
        self.index.get(&id.to_ascii_lowercase()).cloned()
    }

    fn add_graph_link(&mut self, scene: usize, from: &NanoID, to: &NanoID) {
        if let Some(node) = self.scenes[scene].graph.get_mut(from)
            && !node.dest.contains(to)
        {
            node.dest.push(to.clone());
        }
    }

    /// Offers a button leading to `target` as that stage's navigation text.
    fn label(&mut self, target: &NanoID, button: &Button) {
        let description = button.meta.get("description").and_then(Value::as_str);
        let Some(description) = description
            .map(str::trim)
            .filter(|d| !d.is_empty() && !d.eq_ignore_ascii_case("next"))
        else {
            return;
        };
        let priority = button.meta.get("priority").and_then(Value::as_i64).unwrap_or(0);
        let rank = (!looks_like_return(&button.meta), priority);
        if self.labels.get(target).is_none_or(|(best, _)| rank > *best) {
            self.labels.insert(target.clone(), (rank, description.to_string()));
        }
    }

    fn link(&mut self, stage: NanoID, direction: Direction, end: LinkEnd, button: Button) {
        self.navs.entry(stage).or_default().links.push(ExternalLink {
            direction,
            end,
            button,
        });
    }

    /// A button leading from node `from` to node `to`.
    fn navigation(&mut self, from: &str, to: &str, button: Button) {
        match (self.find(from), self.find(to)) {
            (Some((a, source)), Some((b, target))) if a == b => {
                self.add_graph_link(a, &source, &target);
                self.label(&target, &button);
                let nav = self.navs.entry(source).or_default();
                nav.nav.entry(target).or_default().buttons.push(button);
            }
            (Some((_, source)), target) => {
                if let Some((_, id)) = &target {
                    self.label(id, &button);
                }
                let end = target.map_or_else(
                    || LinkEnd::Ostim(to.to_string()),
                    |(_, id)| LinkEnd::Stage(id),
                );
                self.link(source, Direction::Out, end, button);
            }
            (None, Some((_, target))) => {
                self.label(&target, &button);
                let end = LinkEnd::Ostim(from.to_string());
                self.link(target, Direction::In, end, button);
            }
            (None, None) => {}
        }
    }

    /// An unresolved transition target stays in the stage's `destination`.
    fn transition(&mut self, scene: usize, from: &NanoID, to: &str) {
        match self.find(to) {
            Some((other, target)) if other == scene => {
                self.add_graph_link(scene, from, &target);
                let nav = self.navs.entry(from.clone()).or_default();
                nav.nav.entry(target).or_default();
            }
            Some((_, target)) => {
                let button = Button {
                    declared_by: DeclaredBy::Own,
                    meta: Map::new(),
                };
                self.link(from.clone(), Direction::Out, LinkEnd::Stage(target), button);
            }
            None => {}
        }
    }

    /// Targets outside the scene stay in the source data only.
    fn auto(&mut self, scene: usize, from: &NanoID, map: Option<&Value>, actor: Option<usize>) {
        for (event, to) in map.and_then(Value::as_object).into_iter().flatten() {
            let Some((other, target)) = to.as_str().and_then(|to| self.find(to)) else {
                continue;
            };
            if other != scene {
                continue;
            }
            self.add_graph_link(scene, from, &target);
            let nav = self.navs.entry(from.clone()).or_default();
            nav.nav.entry(target).or_default().auto.push(AutoTransition {
                event: event.clone(),
                actor,
            });
        }
    }

    fn node(&mut self, scene: usize, id: &NanoID, node: &ParsedNode, warnings: &mut Vec<String>) {
        let text = |map: &Map<String, Value>, key: &str| {
            map.get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        if let Some(to) = destination(node) {
            self.transition(scene, id, to);
            if let Some(from) = text(&node.json, "origin") {
                let meta = BUTTON_KEYS
                    .iter()
                    .filter_map(|k| Some((k.to_string(), node.json.get(*k)?.clone())))
                    .collect();
                let declared_by = DeclaredBy::Origin;
                self.navigation(&from, &node.id, Button { declared_by, meta });
            }
        } else {
            let entries = node.json.get("navigations").and_then(Value::as_array);
            for entry in entries.into_iter().flatten().filter_map(Value::as_object) {
                let origin = text(entry, "origin");
                let target = text(entry, "destination");
                if origin.is_none() && target.is_none() {
                    warnings.push(format!("{}: dropped an empty navigation", node.id));
                    continue;
                }
                if origin.is_some() && target.is_some() {
                    warnings.push(format!(
                        "{}: navigation has both origin and destination",
                        node.id
                    ));
                }
                let declared_by = if target.is_none() {
                    DeclaredBy::Origin
                } else {
                    DeclaredBy::Own
                };
                let mut meta = entry.clone();
                meta.remove("origin");
                meta.remove("destination");
                self.navigation(
                    origin.as_deref().unwrap_or(&node.id),
                    target.as_deref().unwrap_or(&node.id),
                    Button { declared_by, meta },
                );
            }
        }

        self.auto(scene, id, node.json.get("autoTransitions"), None);
        for (slot, actor) in node.actors().enumerate() {
            self.auto(scene, id, actor.get("autoTransitions"), Some(slot));
        }
    }
}

/// `scenes`, `groups` and `ids` run in parallel. Also picks each scene's root.
pub fn connect(
    scenes: &mut [Scene],
    groups: &[Vec<ParsedNode>],
    ids: &[Vec<NanoID>],
    warnings: &mut Vec<String>,
) -> serde_json::Result<()> {
    let mut index = HashMap::new();
    for (scene, (group, ids)) in groups.iter().zip(ids).enumerate() {
        for (node, id) in group.iter().zip(ids) {
            index
                .entry(node.id.to_ascii_lowercase())
                .or_insert_with(|| (scene, id.clone()));
        }
    }
    let mut graph = Graph {
        scenes,
        index,
        navs: HashMap::new(),
        labels: HashMap::new(),
    };
    for (scene, (group, ids)) in groups.iter().zip(ids).enumerate() {
        for (node, id) in group.iter().zip(ids) {
            graph.node(scene, id, node, warnings);
        }
    }

    let Graph {
        scenes,
        navs,
        labels,
        ..
    } = graph;
    for scene in scenes.iter_mut() {
        for stage in &mut scene.stages {
            // A stage no navigation describes keeps the node name set at stage import.
            if let Some((_, description)) = labels.get(&stage.id) {
                stage.extra.nav_text = description.clone();
            }
            if let Some(nav) = navs.get(&stage.id) {
                nav.write(&mut stage.ostim)?;
            }
        }
        scene.root = scene.stages.first().map(|s| s.id.clone()).unwrap_or_default();
    }
    Ok(())
}
