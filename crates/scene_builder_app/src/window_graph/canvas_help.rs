//! The "?" badge in the bottom-right corner of the graph canvas. Hovering it explains the
//! interactions that aren't obvious from the canvas alone (branching, link editing).

use crate::ui_base::colors;
use egui::{Color32, FontId, Pos2, Rect, Stroke, Vec2};

/// Badge radius in screen px (fixed: it is UI chrome, not part of the zoomable graph).
const HELP_RADIUS: f32 = 11.0;
/// Gap between the badge and the canvas corner.
const HELP_MARGIN: f32 = 14.0;
/// Width of the help popup in screen px.
const HELP_POPUP_W: f32 = 340.0;
/// Gap between the badge and the popup above it.
const HELP_POPUP_GAP: f32 = 8.0;

/// Where the badge sits for a given canvas rect.
fn help_center(rect: Rect) -> Pos2 {
    rect.right_bottom() - Vec2::splat(HELP_MARGIN + HELP_RADIUS)
}

/// True if screen-space point `p` is over the badge.
pub(crate) fn help_badge_contains(rect: Rect, p: Pos2) -> bool {
    help_center(rect).distance(p) <= HELP_RADIUS + 1.5
}

/// Draw the badge and, while `open`, the help popup above it.
///
/// `toggled` is true on the frame the badge itself was clicked (the caller flips `open`).
/// The popup closes from its × button, Escape, or a click anywhere outside it.
pub(crate) fn draw_canvas_help(
    ui: &egui::Ui,
    painter: &egui::Painter,
    palette: &colors::Palette,
    rect: Rect,
    hovered: bool,
    open: &mut bool,
    toggled: bool,
) {
    let center = help_center(rect);
    let lit = hovered || *open;
    let (fill, ring, glyph) = if lit {
        (palette.accent, palette.accent, Color32::WHITE)
    } else {
        (
            palette.graph.bg,
            palette.text_muted.gamma_multiply(0.55),
            palette.text_muted.gamma_multiply(0.9),
        )
    };
    painter.circle_filled(center, HELP_RADIUS, fill);
    painter.circle_stroke(center, HELP_RADIUS, Stroke::new(1.2, ring));
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        "?",
        FontId::proportional(14.0),
        glyph,
    );

    if hovered && !*open {
        egui::Tooltip::always_open(
            ui.ctx().clone(),
            ui.layer_id(),
            egui::Id::unique("graph_canvas_help_hint"),
            egui::PopupAnchor::Pointer,
        )
        .show(|ui| {
            ui.label("Graph help");
        });
    }

    if !*open {
        return;
    }

    let mut close = false;
    let popup = egui::Area::new(egui::Id::unique("graph_canvas_help_popup"))
        .order(egui::Order::Foreground)
        .pivot(egui::Align2::RIGHT_BOTTOM)
        .fixed_pos(Pos2::new(
            rect.right() - HELP_MARGIN,
            center.y - HELP_RADIUS - HELP_POPUP_GAP,
        ))
        .constrain(true)
        .show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(HELP_POPUP_W);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("Graph help").strong().size(15.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(egui::RichText::new("\u{00D7}").size(18.0)).frame(false))
                            .on_hover_text("Close")
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
                ui.separator();
                help_entry(
                    ui,
                    "Adding stages and branches",
                    "Right-click a stage and choose Add Stage (or Add branch, for the start stage \
                     and stages that already have links) to add a copy of it as a new next stage. \
                     A stage with more than one outgoing link is a branch and needs navigation text.",
                );
                help_entry(
                    ui,
                    "Insert a stage into a link",
                    "Click the + in the middle of a link to put a new stage between its two ends.",
                );
                help_entry(
                    ui,
                    "Linking stages",
                    "Drag from the border of one stage onto another stage to link them.",
                );
                help_entry(
                    ui,
                    "Changing where a link goes",
                    "Click an arrowhead to select its link. Drag the arrowhead onto a different \
                     stage to re-route it. Dropping on empty canvas cancels.",
                );
                help_entry(
                    ui,
                    "Reversing the flow",
                    "Right-click a link to flip its direction (A \u{2192} B becomes B \u{2192} A). \
                     Links that already go both ways can't be reversed.",
                );
                help_entry(
                    ui,
                    "Removing links",
                    "Right-click a stage and choose Remove connections to clear all of its links. \
                     Undo restores them.",
                );
            });
        });

    // The click that opened the popup (on the badge) is "elsewhere" on that same frame.
    if (popup.response.clicked_elsewhere() && !toggled)
        || ui.input(|i| i.key_pressed(egui::Key::Escape))
    {
        close = true;
    }
    if close {
        *open = false;
    }
}

/// One heading + paragraph block of the help popup.
fn help_entry(ui: &mut egui::Ui, heading: &str, body: &str) {
    ui.label(egui::RichText::new(heading).strong());
    ui.label(body);
    ui.add_space(4.0);
}
