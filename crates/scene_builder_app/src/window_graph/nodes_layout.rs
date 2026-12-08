//! Layered BFS graph layout for stage nodes.

use crate::app_prefs::constants;
use crate::ui_base::sizing;
use egui::{Pos2, Rect};
use scene_builder_core::definitions::NanoID;
use scene_builder_core::definitions::Node;
use scene_builder_core::package::project::scene::Scene;
use std::collections::{HashMap, HashSet, VecDeque};

/// BFS layered layout from `scene.root`, writing `Node.x` / `Node.y`.
pub fn arrange_all_graph_nodes(scene: &mut Scene, canvas_width: Option<f32>) {
    ensure_all_graph_nodes(scene);

    let node_ids: Vec<NanoID> = scene.stages.iter().map(|s| s.id.clone()).collect();
    if node_ids.is_empty() {
        return;
    }

    let root_id = if node_ids.iter().any(|id| id == &scene.root) {
        scene.root.clone()
    } else {
        node_ids[0].clone()
    };

    // Reflow nodes to fit actual visible canvas width; wrap additional ones to next row.
    let max_per_row = canvas_width
        .map(|w| {
            (((w - constants::DEFAULT_NODE_ORIGIN_X * 2.0) / sizing::LAYOUT_H_GAP).floor() as usize)
                .max(1)
        })
        .unwrap_or(constants::MAX_STAGES_PER_ROW);

    let nodes_hashmap = compute_nodes_layout_hashmap(scene, &root_id, &node_ids, max_per_row);
    for (id, (x, y)) in nodes_hashmap {
        if let Some(node) = scene.graph.get_mut(&id) {
            node.x = x;
            node.y = y;
        }
    }
}

/// True when every node shares the same (x, y).
pub fn nodes_hashmap_all_stacked(scene: &Scene) -> bool {
    let nodes_hashmap: Vec<(f32, f32)> = scene.graph.values().map(|n| (n.x, n.y)).collect();
    if nodes_hashmap.len() < 2 {
        return false;
    }
    let first = nodes_hashmap[0];
    nodes_hashmap.iter().all(|&p| p == first)
}

/// True when every node sits at the origin (or graph is empty).
pub fn nodes_hashmap_all_origin(scene: &Scene) -> bool {
    if scene.graph.is_empty() {
        return !scene.stages.is_empty();
    }
    scene.graph.values().all(|n| n.x == 0.0 && n.y == 0.0)
}

/// Ensure a graph node exists for the given stage ID (or create one).
pub fn ensure_graph_node(scene: &mut Scene, stage_id: &NanoID, index: usize) {
    scene
        .graph
        .entry(stage_id.clone())
        .or_insert_with(|| assign_default_node_coords(index));
}

/// Build a HashMap of stage ID → world position from the current scene graph (or create one).
pub(crate) fn get_nodes_layout_hashmap(scene: &Scene) -> HashMap<NanoID, Pos2> {
    let mut map = HashMap::new();
    for (index, stage) in scene.stages.iter().enumerate() {
        let node = scene
            .graph
            .get(&stage.id)
            .cloned()
            .unwrap_or_else(|| assign_default_node_coords(index));
        map.insert(stage.id.clone(), Pos2::new(node.x, node.y));
    }
    map
}

/// Compute the total bounding rect enclosing all nodes in the given layout.
pub(crate) fn get_nodes_bound_rect(nodes_hashmap: &HashMap<NanoID, Pos2>) -> Option<Rect> {
    if nodes_hashmap.is_empty() {
        return None;
    }
    let mut min = Pos2::new(f32::MAX, f32::MAX);
    let mut max = Pos2::new(f32::MIN, f32::MIN);
    for p in nodes_hashmap.values() {
        min.x = min.x.min(p.x);
        min.y = min.y.min(p.y);
        max.x = max.x.max(p.x + sizing::NODE_CARD_W);
        max.y = max.y.max(p.y + sizing::NODE_CARD_H);
    }
    Some(Rect::from_min_max(min, max))
}

// ─── Private Helpers ──────────────────────────────────────────────

/// Helper to calculate and assign default graph coordinates based on a node's index.
fn assign_default_node_coords(index: usize) -> Node {
    let col = (index % constants::DEFAULT_GRID_COLS) as f32;
    let row = (index / constants::DEFAULT_GRID_COLS) as f32;
    Node {
        dest: Vec::new(),
        x: constants::DEFAULT_NODE_ORIGIN_X + col * sizing::LAYOUT_H_GAP,
        y: constants::DEFAULT_NODE_ORIGIN_Y + row * sizing::LAYOUT_V_GAP,
    }
}

/// Ensures that graph nodes exists for all the stages in a scene.
fn ensure_all_graph_nodes(scene: &mut Scene) {
    let stages: Vec<(NanoID, usize)> = scene
        .stages
        .iter()
        .enumerate()
        .map(|(i, s)| (s.id.clone(), i))
        .collect();
    for (stage_id, i) in stages {
        ensure_graph_node(scene, &stage_id, i);
    }
}

/// Computes a layout HashMap for a subset of nodes in the scene graph.
///
/// This starts from given `root_id` to assign hierarchical levels to connected node.
/// It then calculates 2D coordinates:
/// - **Linear graphs** exceeding `max_per_row` wrap into snaking rows (odd rows run right-to-left).
/// - **Branching graphs** place nodes across horizontal levels (`lv`), wrapping wider
///   sub-rows vertically and offsetting them using branch fractions.
/// - **Orphaned nodes** (unreachable from the root) are grouped and placed at the bottom.
fn compute_nodes_layout_hashmap(
    scene: &Scene,
    root_id: &NanoID,
    node_ids: &[NanoID],
    max_per_row: usize,
) -> HashMap<NanoID, (f32, f32)> {
    let max_per_row = max_per_row.max(1);
    let id_set: HashSet<&NanoID> = node_ids.iter().collect();

    let mut outgoing: HashMap<&NanoID, Vec<&NanoID>> = HashMap::new();
    for id in node_ids {
        let dest: Vec<&NanoID> = scene
            .graph
            .get(id)
            .map(|n| n.dest.iter().filter(|d| id_set.contains(d)).collect())
            .unwrap_or_default();
        outgoing.insert(id, dest);
    }

    let mut level: HashMap<&NanoID, usize> = HashMap::new();
    let mut queue: VecDeque<&NanoID> = VecDeque::new();
    if id_set.contains(root_id) {
        level.insert(root_id, 0);
        queue.push_back(root_id);
    }

    while let Some(id) = queue.pop_front() {
        let lv = *level.get(id).unwrap_or(&0);
        for dest in outgoing.get(id).into_iter().flatten() {
            if !level.contains_key(dest) {
                level.insert(dest, lv + 1);
                queue.push_back(dest);
            }
        }
    }

    let orphans: Vec<&NanoID> = node_ids
        .iter()
        .filter(|id| !level.contains_key(id))
        .collect();

    let mut by_level: HashMap<usize, Vec<&NanoID>> = HashMap::new();
    for (id, lv) in &level {
        by_level.entry(*lv).or_default().push(id);
    }

    let mut ordered: Vec<&NanoID> = Vec::new();
    let mut levels_sorted: Vec<_> = by_level.keys().copied().collect();
    levels_sorted.sort_unstable();
    for lv in &levels_sorted {
        if let Some(ids) = by_level.get(lv) {
            ordered.extend(ids.iter().copied());
        }
    }
    ordered.extend(orphans.iter().copied());

    let linear = orphans.is_empty() && by_level.values().all(|ids| ids.len() <= 1);

    let mut nodes_hashmap = HashMap::new();
    if linear && ordered.len() > max_per_row {
        for (i, id) in ordered.iter().enumerate() {
            let row_idx = i / max_per_row;
            let mut col_idx = i % max_per_row;
            // Snake layout: odd rows run right-to-left so the node that wraps sits
            // directly below the last node of the previous row (short vertical link
            // instead of a long diagonal back to column 0).
            if row_idx % 2 == 1 {
                col_idx = max_per_row - 1 - col_idx;
            }
            let row = row_idx as f32;
            let col = col_idx as f32;
            nodes_hashmap.insert(
                (*id).clone(),
                (
                    constants::DEFAULT_NODE_ORIGIN_X + col * sizing::LAYOUT_H_GAP,
                    constants::DEFAULT_NODE_ORIGIN_Y + row * sizing::LAYOUT_V_GAP,
                ),
            );
        }
    } else {
        // Branching nodes wrap into sub-rows once a level gets wider than the visible canvas.
        let mut row_cursor = 0.0_f32;
        for lv in levels_sorted {
            if let Some(ids) = by_level.get(&lv) {
                let rows_this_level = ids.len().div_ceil(max_per_row).max(1);
                for (i, id) in ids.iter().enumerate() {
                    let sub_row = (i / max_per_row) as f32;
                    let sub_col = (i % max_per_row) as f32;
                    nodes_hashmap.insert(
                        (*id).clone(),
                        (
                            constants::DEFAULT_NODE_ORIGIN_X
                                + (lv as f32) * sizing::LAYOUT_H_GAP
                                + sub_col
                                    * (sizing::LAYOUT_H_GAP * constants::BRANCH_SUB_COL_FRACTION),
                            constants::DEFAULT_NODE_ORIGIN_Y
                                + (row_cursor + sub_row) * sizing::LAYOUT_V_GAP,
                        ),
                    );
                }
                row_cursor += rows_this_level as f32;
            }
        }
        if !orphans.is_empty() {
            let orphan_y = constants::DEFAULT_NODE_ORIGIN_Y + row_cursor * sizing::LAYOUT_V_GAP;
            for (i, id) in orphans.iter().enumerate() {
                let row = (i / max_per_row) as f32;
                let col = (i % max_per_row) as f32;
                nodes_hashmap.insert(
                    (*id).clone(),
                    (
                        constants::DEFAULT_NODE_ORIGIN_X + col * sizing::LAYOUT_H_GAP,
                        orphan_y + row * sizing::LAYOUT_V_GAP,
                    ),
                );
            }
        }
    }
    nodes_hashmap
}
