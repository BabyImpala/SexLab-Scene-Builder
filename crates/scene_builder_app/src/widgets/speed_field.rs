//! One speed row's field: a playback speed slider with an optional DEF marker, framed like the
//! .hkx field. It fills the width it is given; the row's buttons sit beside it.

use egui::{Color32, Label, RichText, Sense, Stroke};

use crate::theme::{colors, sizing};
use crate::widgets::common;

/// A playback speed from `min` to 5.0, on the same slider as the other values. `def` is
/// `Some(selected)` to show the DEF marker (`selected` colours it), or `None` to leave it out.
/// Returns true when DEF was clicked.
pub(crate) fn speed_field(ui: &mut egui::Ui, value: &mut f64, def: Option<bool>, min: f64) -> bool {
    let range = min.min(5.0)..=5.0;
    let dark = ui.visuals().dark_mode;
    let bg = ui.visuals().extreme_bg_color;
    let stroke = ui.visuals().widgets.inactive.bg_stroke;
    let corner_radius = ui.visuals().widgets.inactive.corner_radius;
    let mut default_clicked = false;

    egui::Frame::new()
        .fill(bg)
        .stroke(stroke)
        .corner_radius(corner_radius)
        .inner_margin(egui::Margin::symmetric(
            sizing::TEXT_EDIT_MARGIN_X,
            sizing::TEXT_EDIT_MARGIN_Y,
        ))
        .show(ui, |ui| {
            let row_h = ui.spacing().interact_size.y;
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_height(row_h);
                ui.spacing_mut().item_spacing.x = sizing::HKX_BADGE_GAP;
                let def_w = if def.is_some() {
                    sizing::HKX_SEPARATOR_W + sizing::HKX_BADGE_GAP + sizing::SPEED_DEF_W
                } else {
                    0.0
                };
                let value_part =
                    sizing::HKX_SEPARATOR_W + sizing::HKX_BADGE_GAP + sizing::SPEED_VALUE_W;
                ui.spacing_mut().slider_width = (ui.available_width() - def_w - value_part - 8.0)
                    .max(sizing::FURN_OFFSET_SLIDER_MIN_W);
                let slider = egui::Slider::new(value, range.clone()).show_value(false);
                common::line_slider(ui, slider)
                    .on_hover_text("Playback speed, from 0.1 to 5.0. 1.0 is normal.");
                ui.add(egui::Separator::default().vertical().spacing(sizing::HKX_SEPARATOR_W));
                // The value is plain text: its box is made transparent, but it still types and drags.
                ui.scope(|ui| {
                    let widgets = &mut ui.visuals_mut().widgets;
                    for w in [
                        &mut widgets.inactive,
                        &mut widgets.hovered,
                        &mut widgets.active,
                    ] {
                        w.bg_fill = Color32::TRANSPARENT;
                        w.weak_bg_fill = Color32::TRANSPARENT;
                        w.bg_stroke = Stroke::NONE;
                    }
                    ui.add_sized(
                        egui::vec2(sizing::SPEED_VALUE_W, row_h),
                        egui::DragValue::new(value).range(range).speed(0.01).max_decimals(2),
                    );
                });
                if let Some(selected) = def {
                    ui.add(egui::Separator::default().vertical().spacing(sizing::HKX_SEPARATOR_W));
                    let color = if selected {
                        colors::accent(dark)
                    } else {
                        colors::text_muted(dark)
                    };
                    let resp = ui.add_sized(
                        egui::vec2(sizing::SPEED_DEF_W, row_h),
                        Label::new(RichText::new("DEF").small().monospace().color(color))
                            .sense(Sense::click()),
                    );
                    default_clicked = resp.on_hover_text("The step the stage starts on.").clicked();
                }
            });
        });

    default_clicked
}
