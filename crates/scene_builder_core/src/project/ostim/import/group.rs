//! Nodes -> scenes.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use super::parse::ParsedNode;
use super::stage::destination;

pub fn group_nodes(nodes: Vec<ParsedNode>) -> Vec<Vec<ParsedNode>> {
    let mut index: HashMap<String, usize> = HashMap::new();
    for (i, node) in nodes.iter().enumerate() {
        index.entry(node.id.to_ascii_lowercase()).or_insert(i);
    }
    let find = |id: &str| index.get(&id.to_ascii_lowercase()).copied();

    let keys: Vec<SceneKey> = nodes.iter().map(scene_key).collect();
    let links = navigation_links(&nodes, &find);
    // A node joins a scene only when some link leads into it.
    let entered: HashSet<usize> = links.iter().map(|&(_, to)| to).collect();

    let mut parent: Vec<usize> = (0..nodes.len()).collect();
    for &(from, to) in &links {
        if keys[from] == keys[to] && entered.contains(&from) {
            join(&mut parent, from, to);
        }
    }

    for (i, node) in nodes.iter().enumerate() {
        if destination(node).is_none() || !entered.contains(&i) {
            continue;
        }
        let target = resolve(&nodes, &find, i);
        let origin = node.json.get("origin").and_then(Value::as_str).and_then(&find);
        let home = [target, origin].into_iter().flatten().find(|&h| keys[h] == keys[i]);
        if let Some(home) = home {
            join(&mut parent, i, home);
        }
    }

    let mut members: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..nodes.len() {
        members.entry(root(&mut parent, i)).or_default().push(i);
    }
    let mut groups: Vec<Vec<usize>> = members.into_values().collect();
    for group in &mut groups {
        group.sort_by(|&a, &b| {
            let key = |i: usize| (destination(&nodes[i]).is_some(), nodes[i].id.as_str());
            key(a).cmp(&key(b))
        });
    }
    groups.sort_by(|a, b| {
        b.len()
            .cmp(&a.len())
            .then_with(|| nodes[a[0]].id.cmp(&nodes[b[0]].id))
    });

    let mut slots: Vec<Option<ParsedNode>> = nodes.into_iter().map(Some).collect();
    groups
        .into_iter()
        .map(|group| group.into_iter().filter_map(|i| slots[i].take()).collect())
        .collect()
}

fn resolve(
    nodes: &[ParsedNode],
    find: &impl Fn(&str) -> Option<usize>,
    mut at: usize,
) -> Option<usize> {
    for _ in 0..=nodes.len() {
        match destination(&nodes[at]) {
            Some(next) => at = find(next)?,
            None => return Some(at),
        }
    }
    None
}

/// Nodes share a scene only when both their cast and their furniture match.
type SceneKey = (Vec<String>, String);

fn scene_key(node: &ParsedNode) -> SceneKey {
    let furniture = node
        .json
        .get("furniture")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    (cast(node), furniture)
}

fn cast(node: &ParsedNode) -> Vec<String> {
    node.actors()
        .map(|actor| {
            actor
                .get("intendedSex")
                .or_else(|| actor.get("sex"))
                .and_then(Value::as_str)
                .unwrap_or("any")
                .to_ascii_lowercase()
        })
        .collect()
}

fn navigation_links(
    nodes: &[ParsedNode],
    find: &impl Fn(&str) -> Option<usize>,
) -> Vec<(usize, usize)> {
    let mut links = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        if let Some(dest) = node.json.get("destination").and_then(Value::as_str) {
            if !dest.is_empty() {
                if let Some(to) = find(dest) {
                    links.push((i, to));
                }
            }
            if let Some(from) = node.json.get("origin").and_then(Value::as_str).and_then(find) {
                links.push((from, i));
            }
        }

        let navs = node.json.get("navigations").and_then(Value::as_array);
        for nav in navs.into_iter().flatten().filter_map(Value::as_object) {
            if let Some(dest) = nav.get("destination").and_then(Value::as_str) {
                if !dest.is_empty() {
                    if let Some(to) = find(dest) {
                        links.push((i, to));
                    }
                }
            } else if let Some(from) = nav.get("origin").and_then(Value::as_str).and_then(find) {
                links.push((from, i));
            }
        }

        for map in std::iter::once(&node.json).chain(node.actors()) {
            let auto = map.get("autoTransitions").and_then(Value::as_object);
            for dest in auto.into_iter().flat_map(|m| m.values()).filter_map(Value::as_str) {
                if let Some(to) = find(dest) {
                    links.push((i, to));
                }
            }
        }
    }
    links
}

fn root(parent: &mut [usize], mut at: usize) -> usize {
    while parent[at] != at {
        parent[at] = parent[parent[at]];
        at = parent[at];
    }
    at
}

fn join(parent: &mut [usize], a: usize, b: usize) {
    let (a, b) = (root(parent, a), root(parent, b));
    parent[a.max(b)] = a.min(b);
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/import/group.rs"]
mod tests;
