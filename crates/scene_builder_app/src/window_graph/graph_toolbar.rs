//! Toolbar for the graph canvas (undo/redo, view, arrange, lock, zoom, clear).

use super::graph_structs::{backup_graph_snapshot, graph_topology_differs, GraphAction, GraphView};
use super::graph_toolbar_icons::{toolbar_icon_button, GraphToolbarIcon};
use crate::app_prefs::constants;
use crate::ui_base::colors;
use crate::ui_base::sizing;
use egui::{Button, RichText};
use scene_builder_core::package::project::scene::Scene;

/// Graph canvas toolbar: Undo . Redo \| Center . Fit . Arrange . Lock \| ZoomIn . ZoomOut \| Clear.
pub(crate) fn render_graph_toolbar_ui(
    view: &mut GraphView,
    ui: &mut egui::Ui,
    scene: &mut Scene,
) -> GraphAction {
    let mut action = GraphAction::None;
    let mut dirty = false;

    ui.horizontal(|ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.x = sizing::TOOLBAR_ITEM_SPACING;
        let btn_size = egui::vec2(sizing::TOOLBAR_BTN_W, sizing::TOOLBAR_BTN_H);

        // Undo / Redo
        if ui
            .add_enabled(
                !view.undo_stack.is_empty(),
                Button::new("↺").small().min_size(btn_size),
            )
            .on_hover_text("Undo")
            .clicked()
        {
            // Undoing a pure node move is not an unsaved change.
            let before = backup_graph_snapshot(scene);
            if view.undo(scene) && graph_topology_differs(&before, scene) {
                dirty = true;
            }
        }
        if ui
            .add_enabled(
                !view.redo_stack.is_empty(),
                Button::new("↻").small().min_size(btn_size),
            )
            .on_hover_text("Redo")
            .clicked()
        {
            let before = backup_graph_snapshot(scene);
            if view.redo(scene) && graph_topology_differs(&before, scene) {
                dirty = true;
            }
        }

        ui.separator();

        // View controls
        if toolbar_icon_button(ui, GraphToolbarIcon::CenterNodes, "Center content").clicked() {
            view.center_view(scene);
        }
        if toolbar_icon_button(ui, GraphToolbarIcon::FitNodes, "Fit to screen").clicked() {
            if (view.last_canvas_rect.width() >= constants::TOOLBAR_FIT_MIN_CANVAS)
                && (view.last_canvas_rect.height() >= constants::TOOLBAR_FIT_MIN_CANVAS)
            {
                view.fit_view(view.last_canvas_rect, scene);
            } else {
                view.request_fit();
            }
        }
        if toolbar_icon_button(ui, GraphToolbarIcon::ArrangeNodes, "Arrange nodes").clicked() {
            view.push_undo(scene);
            action = GraphAction::Arrange;
        }

        // Lock toggle
        let lock_resp = ui
            .add_sized(
                btn_size,
                Button::new(if view.locked { "📌" } else { "✋" }).small(),
            )
            .on_hover_text("Lock canvas (disables panning)");
        if lock_resp.clicked() {
            view.locked = !view.locked;
        }

        ui.separator();

        // Zoom buttons
        if ui
            .add_sized(btn_size, Button::new("+").small())
            .on_hover_text("Zoom in")
            .clicked()
        {
            view.zoom_by(constants::GRAPH_ZOOM_IN_FACTOR);
        }
        if ui
            .add_sized(btn_size, Button::new("−").small())
            .on_hover_text("Zoom out")
            .clicked()
        {
            view.zoom_by(constants::GRAPH_ZOOM_OUT_FACTOR);
        }

        ui.separator();

        // Clear button
        if ui
            .add_sized(
                btn_size,
                Button::new(RichText::new("✕").color(colors::BTN_DANGER)).small(),
            )
            .on_hover_text("Clear canvas")
            .clicked()
        {
            action = GraphAction::ClearCanvas;
        }
    });

    if dirty && matches!(action, GraphAction::None) {
        action = GraphAction::Dirty;
    }

    action
}
