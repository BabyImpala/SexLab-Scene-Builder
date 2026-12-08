//! Playback clock and the bottom control panel (play/pause, timeline).

use egui::{Align, Context, Layout, Sense, Ui};

use crate::ui_element::panel_collapse::{paint_rail_header, Chevron};
use crate::window_stage::preview::dialogs::spawn_skeleton_dialog;
use crate::window_stage::preview::loader::sync;
use crate::window_stage::preview::state::{PreviewState, Shared};

use super::draw;

/// The expanded preview panel: collapse header, canvas and playback controls.
/// Returns true when the user clicked the header to collapse it.
pub(crate) fn show(ui: &mut Ui, sh: &Shared) -> bool {
    // Whole header row is the collapse target, like the main window's side panels.
    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    paint_rail_header(ui, rect, "HKX Preview", None, Chevron::Left, resp.hovered());
    ui.add_space(4.0);

    let mut change_skeleton = false;
    {
        let mut st = sh.state.lock().unwrap();
        sync(sh, &mut st, ui.ctx());
        advance(ui.ctx(), &mut st);
        egui::TopBottomPanel::bottom("hkx_preview_controls")
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| change_skeleton = controls(ui, &mut st));
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| draw::canvas(ui, &mut st));
    }
    if change_skeleton {
        spawn_skeleton_dialog(sh.clone(), ui.ctx().clone());
    }
    resp.clicked()
}

/// Advance the playback clock. Call once per frame before drawing.
pub fn advance(ctx: &Context, st: &mut PreviewState) {
    let duration = st.duration();
    if !st.playing || duration <= 0.0 {
        return;
    }
    st.time += ctx.input(|i| i.stable_dt).min(0.1);
    if st.time >= duration {
        if st.looping {
            st.time %= duration;
        } else {
            st.time = duration;
            st.playing = false;
        }
    }
    ctx.request_repaint();
}

/// Returns true when the user asked to pick another skeleton.
pub fn controls(ui: &mut Ui, st: &mut PreviewState) -> bool {
    let mut change_skeleton = false;
    let duration = st.duration();
    let PreviewState {
        actors,
        active,
        playing,
        looping,
        time,
        ..
    } = st;
    ui.add_space(4.0);

    let has_clip = duration > 0.0;
    ui.horizontal(|ui| {
        if ui
            .add_enabled(
                has_clip,
                egui::Button::new(if *playing { "Pause" } else { "Play" }),
            )
            .clicked()
        {
            if !*playing && *time >= duration {
                *time = 0.0;
            }
            *playing = !*playing;
        }
        ui.checkbox(looping, "Loop");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.monospace(format!("{:.2} / {:.2}s", *time, duration));
        });
    });
    // Timeline gets its own full-width row; squeezed into the button row it shrank to a knob.
    ui.spacing_mut().slider_width = ui.available_width();
    ui.add_enabled(
        has_clip,
        egui::Slider::new(time, 0.0..=duration.max(0.001)).show_value(false),
    );

    ui.horizontal(|ui| {
        if let Some(a) = actors.get(*active).filter(|a| !a.event.is_empty()) {
            ui.label(format!("{}.hkx", a.event));
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            change_skeleton = ui.small_button("Load Skeleton").clicked();
        });
    });
    ui.add_space(4.0);
    change_skeleton
}
