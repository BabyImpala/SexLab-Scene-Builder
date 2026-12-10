//! the main entry point for graph canvas UI rendering and interaction handling.

use super::canvas_bg_mesh::draw_canvas_bg_mesh_grid;
use super::edge_links::{compute_edge_path, dist_to_polyline, draw_edge_path};
use super::graph_structs::{backup_graph_snapshot, GraphAction, GraphView};
use super::node_header_buttons::NodeHeaderButton;
use super::nodes_draw::{draw_graph_node, on_node_border};
use super::nodes_layout::{ensure_graph_node, get_nodes_layout_hashmap};
use crate::app_prefs::constants;
use crate::ui_base::colors;
use crate::ui_base::sizing;
use egui::{Pos2, Rect, Sense, Stroke, Vec2};
use scene_builder_core::definitions::NanoID;
use scene_builder_core::package::project::scene::Scene;

/// Run the graph canvas UI (grid, edges, nodes, input) and return the resulting action.
pub(crate) fn render_graph_canvas_ui(
    view: &mut GraphView,
    ui: &mut egui::Ui,
    scene: &mut Scene,
) -> GraphAction {
    let mut action = GraphAction::None;
    let mut dirty = false;
    let mut opened_node_menu = false;
    let (response, mut painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
    let is_dark = ui.visuals().dark_mode;
    let palette = colors::palette(is_dark);
    let rect = response.rect;
    view.last_canvas_rect = rect;
    painter.rect_filled(rect, 0.0, palette.graph.bg);
    painter.set_clip_rect(rect);

    // Auto-fit on first frame or when requested
    if view.needs_fit {
        if rect.width() >= constants::AUTO_FIT_MIN_W && rect.height() >= constants::AUTO_FIT_MIN_H {
            view.fit_view(rect, scene);
            view.zoom = view.zoom.min(constants::AUTO_FIT_MAX_ZOOM);
            view.needs_fit = false;
        }
    }

    // Draw background grid
    draw_canvas_bg_mesh_grid(&painter, rect, view.pan, view.zoom, is_dark);

    let mut nodes_hashmap = get_nodes_layout_hashmap(scene);

    let hover_pos = response.hover_pos();
    let pointer_pos = response.interact_pointer_pos();

    // Compute screen-space rectangles for all nodes (for hit testing)
    let node_rects: Vec<(NanoID, Rect)> = scene
        .stages
        .iter()
        .filter_map(|s| {
            nodes_hashmap.get(&s.id).map(|p| {
                let tl = view.world_to_screen(rect, *p);
                let br = view.world_to_screen(
                    rect,
                    *p + Vec2::new(sizing::NODE_CARD_W, sizing::NODE_CARD_H),
                );
                (s.id.clone(), Rect::from_min_max(tl, br))
            })
        })
        .collect();

    // Find the topmost node at a screen position (last in draw order = topmost).
    let topmost_node_at = |pos: Pos2| -> Option<NanoID> {
        node_rects
            .iter()
            .rev()
            .find(|(_, r)| r.contains(pos))
            .map(|(id, _)| id.clone())
    };

    // Edge rendering
    let edge_color = palette.graph.edge;
    let bidir_color = palette.graph.bidir_edge;
    let edge_stroke = Stroke::new(
        constants::EDGE_STROKE_BASE
            * view.zoom.clamp(
                constants::EDGE_STROKE_ZOOM_MIN,
                constants::EDGE_STROKE_ZOOM_MAX,
            ),
        edge_color,
    );
    let bidir_stroke = Stroke::new(
        constants::BIDIR_EDGE_STROKE_BASE
            * view.zoom.clamp(
                constants::EDGE_STROKE_ZOOM_MIN,
                constants::EDGE_STROKE_ZOOM_MAX,
            ),
        bidir_color,
    );
    let mut edge_paths: Vec<(NanoID, NanoID, Vec<Pos2>)> = Vec::new();

    for (id, node) in &scene.graph {
        let Some(from) = nodes_hashmap.get(id).copied() else {
            continue;
        };
        let sibling_count = node.dest.len();
        for (sib_idx, dest) in node.dest.iter().enumerate() {
            let Some(to) = nodes_hashmap.get(dest).copied() else {
                continue;
            };
            let is_bidir = scene
                .graph
                .get(dest)
                .is_some_and(|back| back.dest.iter().any(|d| d == id));
            let stroke = if is_bidir { bidir_stroke } else { edge_stroke };
            let fan_offset = if sibling_count > 1 {
                let spacing = (sizing::EDGE_FAN_BASE_SPACING / (sibling_count as f32).sqrt())
                    .max(sizing::EDGE_FAN_MIN_SPACING);
                (sib_idx as f32 - (sibling_count as f32 - 1.0) * 0.5) * spacing
            } else {
                0.0
            };
            let path = compute_edge_path(
                |r, p| view.world_to_screen(r, p),
                rect,
                from,
                to,
                fan_offset,
            );
            draw_edge_path(&painter, &path, stroke, view.zoom);
            edge_paths.push((id.clone(), dest.clone(), path));
        }
    }

    // Draw connect-drag rubber band
    if let (Some(from_id), Some(pointer)) = (&view.connect_drag, hover_pos) {
        if let Some(from) = nodes_hashmap.get(from_id).copied() {
            let pointer_world = view.screen_to_world(rect, pointer);
            let (start_world, _) = super::edge_links::best_port(from, pointer_world);
            let start = view.world_to_screen(rect, start_world);
            draw_edge_path(&painter, &[start, pointer], edge_stroke, view.zoom);
        }
    }

    // Right-click: on a node opens the stage context menu; on an edge deletes it.
    if response.secondary_clicked() {
        if let Some(pos) = pointer_pos {
            if let Some(id) = topmost_node_at(pos) {
                view.node_menu = Some((id, pos));
                opened_node_menu = true;
            } else {
                view.node_menu = None;
                let hit = edge_paths
                    .iter()
                    .find(|(_, _, path)| dist_to_polyline(pos, path) <= constants::EDGE_HIT_DIST)
                    .map(|(a, b, _)| (a.clone(), b.clone()));
                if let Some((from, to)) = hit {
                    view.push_undo(scene);
                    if let Some(node) = scene.graph.get_mut(&from) {
                        node.dest.retain(|d| d != &to);
                    }
                    dirty = true;
                }
            }
        }
    }

    // ─── Node rendering ───────────────────────────────────────────
    let mut clicked: Option<NanoID> = None;
    let mut double: Option<NanoID> = None;
    let mut button_hit: Option<(NanoID, NodeHeaderButton)> = None;
    let mut hover_button = false;

    for stage in &scene.stages {
        let Some(pos) = nodes_hashmap.get(&stage.id).copied() else {
            continue;
        };
        let node_rect = {
            let tl = view.world_to_screen(rect, pos);
            let br = view.world_to_screen(
                rect,
                pos + Vec2::new(sizing::NODE_CARD_W, sizing::NODE_CARD_H),
            );
            Rect::from_min_max(tl, br)
        };
        // Skip nodes that are way off-screen (with some margin for edges/selection)
        if !rect.intersects(node_rect.expand(constants::NODE_CULL_MARGIN * view.zoom)) {
            continue;
        }

        let is_root = scene.root == stage.id;
        let is_sink = scene
            .graph
            .get(&stage.id)
            .map(|n| n.dest.is_empty())
            .unwrap_or(true);
        let is_branching = scene
            .graph
            .get(&stage.id)
            .map(|n| n.dest.len() > 1)
            .unwrap_or(false);
        let hovered = hover_pos.map(|p| node_rect.contains(p)).unwrap_or(false);

        let buttons = draw_graph_node(
            ui,
            &painter,
            &palette,
            stage,
            node_rect,
            is_root,
            is_sink,
            is_branching,
            hovered,
            view.selected.as_ref() == Some(&stage.id),
            view.connect_drag.as_ref() == Some(&stage.id),
            view.zoom,
        );

        // Check for button hovers/clicks
        if hovered {
            if let Some(p) = hover_pos {
                for (r, b) in &buttons {
                    if r.contains(p) {
                        hover_button = true;
                        if response.clicked() {
                            button_hit = Some((stage.id.clone(), *b));
                        }
                    }
                }
            }
        }

        // Check for node click/double-click
        if let Some(p) = pointer_pos {
            if node_rect.contains(p) && button_hit.is_none() && !hover_button {
                if response.double_clicked() {
                    double = Some(stage.id.clone());
                } else if response.clicked() {
                    clicked = Some(stage.id.clone());
                }
            }
        }
    }

    // ─── Drag start handling ──────────────────────────────────────
    if response.drag_started_by(egui::PointerButton::Primary) {
        if let Some(p) = pointer_pos {
            let port_hit = if hover_button {
                None
            } else {
                scene.stages.iter().rev().find_map(|s| {
                    let pos = nodes_hashmap.get(&s.id)?;
                    on_node_border(rect, *pos, p, |r, w| view.world_to_screen(r, w), view.zoom)
                        .then(|| s.id.clone())
                })
            };
            if let Some(id) = port_hit {
                view.connect_drag = Some(id);
                view.pending_node = None;
                view.panning_bg = false;
            } else if hover_button {
                view.pending_node = None;
                view.panning_bg = false;
            } else if let Some(id) = topmost_node_at(p) {
                view.pending_node = Some(id.clone());
                view.drag_accum = Vec2::ZERO;
                view.drag_snapshot = Some(backup_graph_snapshot(scene));
                view.selected = Some(id);
                view.panning_bg = false;
            } else if !view.locked {
                view.panning_bg = true;
                view.pending_node = None;
                view.dragging_node = None;
            }
        }
    }

    // Middle-button drag always pans; right-button drag pans only on the
    // background, so it never fights the right-click node context menu.
    if response.drag_started_by(egui::PointerButton::Middle) {
        if !view.locked {
            view.panning_bg = true;
            view.pending_node = None;
        }
    }
    if response.drag_started_by(egui::PointerButton::Secondary) {
        let over_node = pointer_pos.and_then(|p| topmost_node_at(p)).is_some();
        if !view.locked && !over_node {
            view.panning_bg = true;
            view.pending_node = None;
        }
    }

    // ─── Drag motion handling ───────────────────────────────────────
    let primary_drag = response.dragged_by(egui::PointerButton::Primary);
    let mid_right_drag = response.dragged_by(egui::PointerButton::Middle)
        || response.dragged_by(egui::PointerButton::Secondary);

    if primary_drag || mid_right_drag {
        ui.ctx().request_repaint();
        let delta = response.drag_delta();

        if view.connect_drag.is_some() {
            // Connect drag — just track, drawing happens at top of next frame
        } else if (view.panning_bg || mid_right_drag) && !view.locked {
            view.pan += delta / view.zoom;
        } else if let Some(id) = view.pending_node.clone() {
            view.drag_accum += delta;
            if view.drag_accum.length() >= constants::DRAG_THRESHOLD {
                view.dragging_node = Some(id);
                view.pending_node = None;
                let world_delta = view.drag_accum / view.zoom;
                if let Some(node) = scene.graph.get_mut(view.dragging_node.as_ref().unwrap()) {
                    node.x += world_delta.x;
                    node.y += world_delta.y;
                    dirty = true;
                }
                view.drag_accum = Vec2::ZERO;
            }
        } else if let Some(id) = view.dragging_node.clone() {
            if primary_drag {
                let world_delta = delta / view.zoom;
                if let Some(pos) = nodes_hashmap.get_mut(&id) {
                    *pos += world_delta;
                }
                if let Some(node) = scene.graph.get_mut(&id) {
                    node.x += world_delta.x;
                    node.y += world_delta.y;
                    dirty = true;
                } else if let Some(pos) = nodes_hashmap.get(&id).copied() {
                    ensure_graph_node(scene, &id, 0);
                    if let Some(node) = scene.graph.get_mut(&id) {
                        node.x = pos.x;
                        node.y = pos.y;
                        dirty = true;
                    }
                }
            }
        }
    }

    // ─── Drag end handling ──────────────────────────────────────────
    if response.drag_stopped() {
        // Complete connect-drag: create edge
        if let Some(from) = view.connect_drag.take() {
            if let Some(p) = hover_pos.or(pointer_pos) {
                if let Some(target) = topmost_node_at(p) {
                    if target != from {
                        view.push_undo(scene);
                        ensure_graph_node(scene, &from, 0);
                        if let Some(node) = scene.graph.get_mut(&from) {
                            if !node.dest.iter().any(|d| d == &target) {
                                node.dest.push(target.clone());
                                dirty = true;
                            }
                        }
                        ensure_graph_node(scene, &target, 0);
                    }
                }
            }
        }
        // Record undo snapshot if position changed
        if dirty {
            if let Some(snap) = view.drag_snapshot.take() {
                view.undo_stack.push(snap);
                view.redo_stack.clear();
            }
        }
        // Reset all drag state
        view.dragging_node = None;
        view.pending_node = None;
        view.panning_bg = false;
        view.drag_accum = Vec2::ZERO;
        view.drag_snapshot = None;
    }

    // ─── Scroll zoom ────────────────────────────────────────────────
    if response.hovered() {
        let scroll = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.0 {
            let factor = (scroll * constants::SCROLL_ZOOM_SENSITIVITY).exp();
            if let Some(pointer) = hover_pos {
                view.zoom_at(rect, pointer, factor);
            } else {
                view.zoom_by(factor);
            }
            ui.ctx().request_repaint();
        }
    }

    // ─── Action dispatch ────────────────────────────────────────────
    if let Some((id, btn)) = button_hit {
        view.selected = Some(id.clone());
        action = match btn {
            NodeHeaderButton::Edit => GraphAction::OpenEditor(id),
            NodeHeaderButton::Clone => GraphAction::CloneStage(id),
            NodeHeaderButton::CloneTo => GraphAction::CloneStageTo(id),
            NodeHeaderButton::Root => GraphAction::SetRoot(id),
            NodeHeaderButton::Delete => GraphAction::DeleteStage(id),
        };
    } else if let Some(id) = double {
        view.selected = Some(id.clone());
        action = GraphAction::OpenEditor(id);
    } else if let Some(id) = clicked {
        view.selected = Some(id.clone());
        action = GraphAction::Select(id);
    } else if response.clicked()
        && view.dragging_node.is_none()
        && view.pending_node.is_none()
        && !view.panning_bg
        && !hover_button
    {
        if let Some(pos) = pointer_pos {
            if topmost_node_at(pos).is_none() {
                view.selected = None;
            }
        }
    }

    // ─── Right-click node context menu ──────────────────────────────
    if let Some((id, pos)) = view.node_menu.clone() {
        let mut picked: Option<GraphAction> = None;
        let mut close = false;
        let mut remove_links = false;
        let popup = egui::Area::new(egui::Id::unique("stage_node_ctx"))
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .constrain(true)
            .show(ui.ctx(), |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_min_width(160.0);
                    if ui.button("Edit").clicked() {
                        picked = Some(GraphAction::OpenEditor(id.clone()));
                    }
                    if ui.button("Clone").clicked() {
                        picked = Some(GraphAction::CloneStage(id.clone()));
                    }
                    if ui.button("Clone to…").clicked() {
                        picked = Some(GraphAction::CloneStageTo(id.clone()));
                    }
                    if ui.button("Mark as root").clicked() {
                        picked = Some(GraphAction::SetRoot(id.clone()));
                    }
                    if ui.button("Remove connections").clicked() {
                        remove_links = true;
                    }
                    ui.separator();
                    if ui
                        .add(egui::Button::new(
                            egui::RichText::new("Delete").color(colors::BTN_DANGER),
                        ))
                        .clicked()
                    {
                        picked = Some(GraphAction::DeleteStage(id.clone()));
                    }
                });
            });
        if remove_links {
            view.push_undo(scene);
            if let Some(node) = scene.graph.get_mut(&id) {
                node.dest.clear();
            }
            for node in scene.graph.values_mut() {
                node.dest.retain(|d| d != &id);
            }
            dirty = true;
            close = true;
        }
        if picked.is_some() {
            close = true;
        }
        // The RMB that opened the menu is "elsewhere" on this frame.
        if popup.response.clicked_elsewhere() && !opened_node_menu {
            close = true;
        }
        if let Some(act) = picked {
            view.selected = Some(id.clone());
            action = act;
        }
        if close {
            view.node_menu = None;
        }
    }

    // Mark dirty if graph was modified but no stronger action was generated
    if dirty {
        match action {
            GraphAction::OpenEditor(_)
            | GraphAction::SetRoot(_)
            | GraphAction::DeleteStage(_)
            | GraphAction::CloneStage(_)
            | GraphAction::CloneStageTo(_)
            | GraphAction::ClearCanvas
            | GraphAction::Arrange => {}
            _ => action = GraphAction::Dirty,
        }
    }

    action
}
