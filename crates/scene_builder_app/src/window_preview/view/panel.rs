//! Playback clock and the bottom control panel (play/pause, timeline).

use egui::{Align, Context, Layout, Ui};

use crate::window_preview::state::PreviewState;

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
    let PreviewState { actors, active, playing, looping, time, .. } = st;
    ui.add_space(4.0);

    ui.horizontal(|ui| {
        let has_clip = duration > 0.0;
        if ui.add_enabled(has_clip, egui::Button::new(if *playing { "Pause" } else { "Play" })).clicked() {
            if !*playing && *time >= duration {
                *time = 0.0;
            }
            *playing = !*playing;
        }
        ui.checkbox(looping, "Loop");
        ui.spacing_mut().slider_width = (ui.available_width() - 140.0).max(60.0);
        ui.add_enabled(has_clip, egui::Slider::new(time, 0.0..=duration.max(0.001)).show_value(false));
        ui.monospace(format!("{:.2} / {:.2}s", *time, duration));
    });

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
