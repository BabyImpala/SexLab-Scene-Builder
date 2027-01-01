//! Layered graph layout for stage nodes.

use std::collections::{HashMap, HashSet, VecDeque};

use egui::{Pos2, Rect, vec2};
use graphlay::{Direction, GraphBuilder, Size, TreeOptions, tree};
use scene_builder_core::definitions::{NanoID, Node};
use scene_builder_core::project::package::scene::Scene;

use super::super::links::routing::route_links;
use crate::config::constants;
use crate::theme::sizing;

/// Lay the stages out as left-to-right tidy trees, writing `Node.x` / `Node.y`.
pub fn arrange_all_graph_nodes(scene: &mut Scene) {
    for (index, stage) in scene.stages.iter().enumerate() {
        let entry = scene.graph.entry(stage.id.clone());
        entry.or_insert_with(|| assign_default_node_coords(index));
    }
    for (id, (x, y)) in compute_nodes_layout_hashmap(scene) {
        if let Some(node) = scene.graph.get_mut(&id) {
            (node.x, node.y) = (x, y);
        }
    }
}

/// True when the scene was never laid out: every node on one spot (a lone node only if that spot
/// is the origin), or stages with no graph at all.
pub fn needs_arrange(scene: &Scene) -> bool {
    let mut positions = scene.graph.values().map(|n| (n.x, n.y));
    let Some(first) = positions.next() else {
        return !scene.stages.is_empty();
    };
    (scene.graph.len() > 1 || first == (0.0, 0.0)) && positions.all(|p| p == first)
}

/// Ensure a graph node exists for the given stage ID (or create one).
pub fn ensure_graph_node(scene: &mut Scene, stage_id: &NanoID, index: usize) {
    scene
        .graph
        .entry(stage_id.clone())
        .or_insert_with(|| assign_default_node_coords(index));
}

/// Build a HashMap of stage ID → world position, with a grid slot for stages not in the graph.
pub(crate) fn get_nodes_layout_hashmap(scene: &Scene) -> HashMap<NanoID, Pos2> {
    scene
        .stages
        .iter()
        .enumerate()
        .map(|(index, stage)| {
            let node = scene.graph.get(&stage.id);
            let pos = node.map_or_else(|| default_node_pos(index), |n| Pos2::new(n.x, n.y));
            (stage.id.clone(), pos)
        })
        .collect()
}

/// Compute the total bounding rect enclosing all nodes in the given layout.
pub(crate) fn get_nodes_bound_rect(nodes_hashmap: &HashMap<NanoID, Pos2>) -> Option<Rect> {
    let size = vec2(sizing::NODE_CARD_W, sizing::NODE_CARD_H);
    nodes_hashmap
        .values()
        .map(|&p| Rect::from_min_size(p, size))
        .reduce(Rect::union)
}

/// Bounding rect of everything drawn on the canvas: the nodes plus every routed link, so a link
/// detouring outside the cards counts towards fitting and centring the view.
pub(crate) fn get_content_bound_rect(
    scene: &Scene,
    nodes_hashmap: &HashMap<NanoID, Pos2>,
) -> Option<Rect> {
    let routes = route_links(nodes_hashmap, scene);
    let paths = routes.values().flatten().flatten();
    Some(
        paths.fold(get_nodes_bound_rect(nodes_hashmap)?, |bounds, path| {
            bounds.union(Rect::from_points(path))
        }),
    )
}

fn default_node_pos(index: usize) -> Pos2 {
    let col = (index % constants::DEFAULT_GRID_COLS) as f32;
    let row = (index / constants::DEFAULT_GRID_COLS) as f32;
    Pos2::new(
        constants::DEFAULT_NODE_ORIGIN_X + col * sizing::LAYOUT_H_GAP,
        constants::DEFAULT_NODE_ORIGIN_Y + row * sizing::LAYOUT_V_GAP,
    )
}

fn assign_default_node_coords(index: usize) -> Node {
    let pos = default_node_pos(index);
    Node {
        dest: Vec::new(),
        x: pos.x,
        y: pos.y,
    }
}

type NodePositions = HashMap<NanoID, (f32, f32)>;

fn dests<'a>(scene: &'a Scene, id: &NanoID) -> &'a [NanoID] {
    scene.graph.get(id).map_or(&[][..], |n| n.dest.as_slice())
}

fn children_by_row<'a>(scene: &Scene, children: &'a [NanoID]) -> Vec<&'a NanoID> {
    let row = |id: &NanoID| scene.graph.get(id).map_or(f32::MAX, |n| n.y);
    let mut ordered: Vec<&NanoID> = children.iter().collect();
    ordered.sort_by(|a, b| row(a).total_cmp(&row(b)));
    ordered
}

/// Positions from `graphlay`'s tidy tree, one tree below the other. The scene root's tree comes
/// first. Trees are built breadth first; links left out of them (returns, second parents) are
/// only routed.
fn compute_nodes_layout_hashmap(scene: &Scene) -> NodePositions {
    let ids: Vec<&NanoID> = scene.stages.iter().map(|s| &s.id).collect();
    let known: HashSet<&NanoID> = ids.iter().copied().collect();
    let has_parent: HashSet<&NanoID> = scene
        .graph
        .iter()
        .flat_map(|(from, n)| n.dest.iter().filter(move |d| *d != from))
        .collect();
    let starts = known
        .get(&scene.root)
        .copied()
        .into_iter()
        .chain(ids.iter().copied().filter(|id| !has_parent.contains(id)))
        .chain(ids.iter().copied());

    let options = TreeOptions {
        direction: Direction::LeftRight,
        sibling_gap: f64::from(sizing::TREE_ROW_GAP),
        subtree_gap: f64::from(sizing::TREE_ROW_GAP),
        row_gap: f64::from(sizing::LINK_COLUMN_GAP),
        ..Default::default()
    };
    let (w, h) = (sizing::NODE_CARD_W, sizing::NODE_CARD_H);
    let size = Size::new(f64::from(w), f64::from(h));
    let mut seen: HashSet<&NanoID> = HashSet::new();
    let mut positions = NodePositions::new();
    let mut top = constants::DEFAULT_NODE_ORIGIN_Y;
    for start in starts {
        if !seen.insert(start) {
            continue;
        }
        let mut graph = GraphBuilder::new();
        // Each member with its box, in breadth-first order.
        let mut members = vec![(start, graph.add_box(size))];
        let mut queue = VecDeque::from([0]);
        while let Some(parent) = queue.pop_front() {
            let (id, parent_box) = members[parent];
            for d in children_by_row(scene, dests(scene, id)) {
                if known.contains(d) && seen.insert(d) {
                    let child_box = graph.add_box(size);
                    graph.connect(parent_box, child_box);
                    queue.push_back(members.len());
                    members.push((d, child_box));
                }
            }
        }
        let layout = match tree::layout(&graph.build(), &options) {
            Ok(layout) => layout,
            Err(e) => {
                log::warn!("auto-arrange failed: {e}");
                continue;
            }
        };

        let mut bottom = top;
        for (&(id, _), node) in members.iter().zip(&layout.nodes) {
            let x = constants::DEFAULT_NODE_ORIGIN_X + node.center.x as f32 - w * 0.5;
            let y = top + node.center.y as f32 - h * 0.5;
            bottom = bottom.max(y + h);
            positions.insert(id.clone(), (x, y));
        }
        top = bottom + sizing::TREE_ROW_GAP;
    }
    positions
}

#[cfg(test)]
#[path = "../../../tests/unit/graph/layout.rs"]
mod tests;
