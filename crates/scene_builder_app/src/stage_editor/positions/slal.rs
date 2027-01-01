//! SLAL-only per-position fields, shown in the Extra Fields card.

use scene_builder_core::project::package::scene::position::Position;

use crate::theme::sizing;
use crate::widgets::chips::chip;
use crate::widgets::common;

/// Add Cum | SOS Angle, then the toggles.
pub(crate) fn slal_position_form(ui: &mut egui::Ui, pos: &mut Position, tab: usize) {
    common::assert_fill_width(ui);
    ui.spacing_mut().item_spacing.y = sizing::FORM_ROW_GAP;

    // One label width for both columns, so the fields beside them are equal.
    let label_w = common::label_width(ui, &["SOS Angle", "Add Cum"]);

    common::columns_with_gap(ui, sizing::SE_STAGE_COL_GAP, |cols| {
        // Add Cum
        cols[0].horizontal(|ui| {
            common::label_cell(
                ui,
                label_w,
                "Add Cum",
                "SLAL only. Which acts this position should be treated as having \
                 received cum from, for packs that infer this from tags on \
                 import/export.",
            );
            const ADD_CUM_OPTIONS: [(i32, &str); 8] = [
                (0, "None"),
                (1, "Vaginal"),
                (2, "Oral"),
                (4, "Anal"),
                (3, "VaginalOral"),
                (5, "VaginalAnal"),
                (6, "OralAnal"),
                (7, "VaginalOralAnal"),
            ];
            let current_label = ADD_CUM_OPTIONS
                .iter()
                .find(|(v, _)| *v == pos.slal_opts.add_cum)
                .map(|(_, l)| *l)
                .unwrap_or("None");
            egui::ComboBox::from_id_salt(("add_cum", tab))
                .width(ui.available_width())
                .selected_text(current_label)
                .show_ui(ui, |ui| {
                    for (value, label) in ADD_CUM_OPTIONS {
                        ui.selectable_value(&mut pos.slal_opts.add_cum, value, label);
                    }
                });
        });
        // SOS Angle (same slider style as the offsets)
        cols[1].horizontal(|ui| {
            common::label_cell(
                ui,
                label_w,
                "SOS Angle",
                "Schlong (SOS) angle for this position, from -9 to 9. Used by SLAL.",
            );
            // Value is a single digit (-9..9): reserve a narrow number box; the rail fills the rest.
            let reserve = sizing::SOS_VALUE_BOX_W + ui.spacing().item_spacing.x;
            ui.spacing_mut().slider_width =
                (ui.available_width() - reserve).max(sizing::FURN_OFFSET_SLIDER_MIN_W);
            let mut schlong: i32 = pos.slal_opts.schlong as i32;
            if common::line_slider(ui, egui::Slider::new(&mut schlong, -9..=9)).changed() {
                pos.slal_opts.schlong = schlong.clamp(-9, 9) as i8;
            }
        });
    });

    // Open Mouth / Strap-on / Silent
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing =
            egui::vec2(sizing::FURN_FLAGS_ITEM_SPACING.0, sizing::FORM_ROW_GAP);
        if chip::circle_chip(ui, pos.slal_opts.open_mouth, "Open Mouth", true)
            .on_hover_text("SLAL only.")
            .clicked()
        {
            pos.slal_opts.open_mouth = !pos.slal_opts.open_mouth;
        }
        let on = pos.has_strap_on();
        if chip::circle_chip(ui, on, "Strap-on", true).on_hover_text("Equips a strap-on on this actor.\nWhat it's for: positions that use a strap-on.\nHow it's stored: the SLAL strap-on flag and the penis requirement. OStim equips a strap-on when that requirement is present and the actor has no schlong. An MCM option can unequip it when it isn't needed.\nDefault: off. A position that requires penis on a non-male actor shows as on.").clicked() {
            pos.slal_opts.strap_on = !pos.slal_opts.strap_on;
        }
        if chip::circle_chip(ui, pos.slal_opts.silent, "Silent", true)
            .on_hover_text("SLAL only.")
            .clicked()
        {
            pos.slal_opts.silent = !pos.slal_opts.silent;
        }
    });
}
