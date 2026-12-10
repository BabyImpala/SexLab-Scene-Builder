//! Graph canvas structs, actions, and enums.

use egui::{Pos2, Rect, Vec2};
use std::collections::HashSet;
use scene_builder_core::definitions::NanoID;
use scene_builder_core::definitions::Node;
use scene_builder_core::package::project::scene::stage::Stage;
use scene_builder_core::package::project::scene::Scene;

// ─── Graph Viewport ───────────────────────────────────────────────

/// Viewport and interaction state for the graph canvas.
#[derive(Debug, Clone)]
pub struct GraphView {
    pub pan: Vec2,                                   // Pan offset in world units.
    pub zoom: f32,                                   // Current zoom factor (1.0 = 100%).
    pub selected: Option<NanoID>,                    // Currently selected stage ID, if any.
    pub locked: bool,    // When true, panning and node dragging are disabled.
    pub needs_fit: bool, // If true, fit the view on next frame (e.g., after scene switch).
    pub(crate) last_canvas_rect: Rect, // Last graph canvas rect — used by the header toolbar Fit action.
    pub(crate) undo_stack: Vec<GraphSnapshot>, // Undo stack of graph snapshots.
    pub(crate) redo_stack: Vec<GraphSnapshot>, // Redo stack of graph snapshots.
    pub(crate) connect_drag: Option<NanoID>, // Port-drag connect in progress (source node ID).
    pub(crate) selected_edge: Option<(NanoID, NanoID)>, // Selected link (source, destination), if any.
    pub(crate) reconnect_drag: Option<(NanoID, NanoID)>, // Arrowhead drag in progress (source, destination being moved).
    pub(crate) help_open: bool, // Whether the "?" help popup is showing.
    pub(crate) unedited: HashSet<NanoID>, // Cloned / inserted stages the user hasn't edited yet (this session).
    pub(crate) dragging_node: Option<NanoID>, // Currently dragging node ID, if any.
    pub(crate) pending_node: Option<NanoID>, // Node under pointer awaiting drag threshold before move begins.
    pub(crate) drag_accum: Vec2, // Accumulated drag delta since press (for threshold detection).
    pub(crate) panning_bg: bool, // Whether user is currently panning the background (not a node).
    pub(crate) drag_snapshot: Option<GraphSnapshot>, // Snapshot taken at drag start (for undo if position changes).
    /// Right-click menu on a stage node (id + screen pos).
    pub(crate) node_menu: Option<(NanoID, Pos2)>,
}

impl Default for GraphView {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            selected: None,
            locked: false,
            needs_fit: true,
            last_canvas_rect: Rect::NOTHING,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            connect_drag: None,
            selected_edge: None,
            reconnect_drag: None,
            help_open: false,
            unedited: HashSet::new(),
            dragging_node: None,
            pending_node: None,
            drag_accum: Vec2::ZERO,
            panning_bg: false,
            drag_snapshot: None,
            node_menu: None,
        }
    }
}

// ─── Graph Actions ────────────────────────────────────────────────

/// Actions that can result from graph canvas interaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphAction {
    None,                 // No action.
    Select(NanoID),       // User selected a stage.
    OpenEditor(NanoID),   // User double-clicked or clicked Edit — open stage editor.
    SetRoot(NanoID),      // User marked a stage as root.
    DeleteStage(NanoID),  // User deleted a stage.
    CloneStage(NanoID),   // User cloned a stage (in-place).
    CloneStageTo(NanoID), // User chose "Clone to…" — prompts for target scene.
    Arrange,              // User requested auto-arrange.
    ClearCanvas,          // User asked to clear the canvas (app confirms before wiping).
    Dirty,                // Scene graph mutated (edge added/removed, stage added/removed...).
    AddStage,             // Add the first stage to an empty scene.
    /// Insert a stage into the link from `from` to `via` (`from → new → via`).
    InsertStage { from: NanoID, via: NanoID },
}

// ─── Graph Snapshots ──────────────────────────────────────────────

/// Snapshot of graph state for undo/redo support.
#[derive(Debug, Clone)]
pub struct GraphSnapshot {
    pub stages: Vec<Stage>,
    pub nodes: Vec<(NanoID, Node)>,
    pub root: NanoID,
}

pub(crate) fn backup_graph_snapshot(scene: &Scene) -> GraphSnapshot {
    GraphSnapshot {
        stages: scene.stages.clone(),
        nodes: scene
            .graph
            .iter()
            .map(|(id, node)| (id.clone(), node.clone()))
            .collect(),
        root: scene.root.clone(),
    }
}

/// True if `scene` differs from `before` in anything but node positions (stages, links, root).
/// Moving nodes around is a view concern and must not count as an unsaved change.
pub(crate) fn graph_topology_differs(before: &GraphSnapshot, scene: &Scene) -> bool {
    if before.root != scene.root
        || before.stages.len() != scene.stages.len()
        || before
            .stages
            .iter()
            .zip(&scene.stages)
            .any(|(a, b)| a.id != b.id)
    {
        return true;
    }
    let dests_before: std::collections::HashMap<&NanoID, &Vec<NanoID>> =
        before.nodes.iter().map(|(id, n)| (id, &n.dest)).collect();
    if dests_before.len() != scene.graph.len() {
        return true;
    }
    scene
        .graph
        .iter()
        .any(|(id, n)| dests_before.get(id).map_or(true, |d| **d != n.dest))
}

pub(crate) fn restore_graph_snapshot(scene: &mut Scene, snapshot: &GraphSnapshot) {
    scene.stages = snapshot.stages.clone();
    scene.graph.clear();
    for (id, node) in &snapshot.nodes {
        scene.graph.insert(id.clone(), node.clone());
    }
    scene.root = snapshot.root.clone();
}
