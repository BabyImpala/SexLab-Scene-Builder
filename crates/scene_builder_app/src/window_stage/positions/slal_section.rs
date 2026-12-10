//! SLAL Compatibility section: everything that only matters when exporting to SLAL, kept out of
//! the main Positions card.
//!
//! Holds the stage-level Sound (SLAL) row at the top, then a "Positions" card with the same tab strip as the main Positions card (they share
//! `state.active_tab`) and the SLAL-only variables of the selected position.

use scene_builder_core::package::project::scene::position::Position;

use crate::ui_base::sizing;
use crate::ui_element::{chip_widgets, widgets};

use super::super::editor_states::StageEditorState;
use super::super::header;
use super::position_form::{label_cell, section_box};
use super::positions_section::tabbed_positions;

/// Body of the collapsible "SLAL Compatibility" card.
pub(crate) fn render_slal_section(ui: &mut egui::Ui, state: &mut StageEditorState) {
    // Stage-level SLAL setting first, in the left half so it lines up with the grid below.
    widgets::columns_with_gap(ui, sizing::COL_PAIR_GAP, |cols| {
        header::sound_row(&mut cols[0], state)
    });
    ui.add_space(sizing::FORM_CARD_GAP);

    section_box(ui, "Positions", Some(POSITIONS_INFO), false, None, |ui| {
        tabbed_positions(ui, state, |ui, state, tab| {
            let pos = &mut state.draft.positions[tab];
            slal_position_form(ui, pos, tab);
        });
    });
}

const POSITIONS_INFO: &str = "Variables that only SLAL understands, set per position. Pick the \
position with the tabs, same as in the Positions card above.";

/// Two aligned rows of two columns:
///   row 1: Event Name | SOS Angle slider
///   row 2: Add Cum | Open Mouth / Strap-on / Silent toggles
fn slal_position_form(ui: &mut egui::Ui, pos: &mut Position, tab: usize) {
    widgets::assert_fill_width(ui);
    ui.spacing_mut().item_spacing.y = sizing::FORM_ROW_GAP;

    // ---------------------------------- Row 1 ----------------------------------
    widgets::columns_with_gap(ui, sizing::COL_PAIR_GAP, |cols| {
        // Event Name
        cols[0].horizontal(|ui| {
            label_cell(
                ui,
                "Event Name",
                "Only used for SLAL export/import. If every position in \
                 the scene has a unique Event Name, SLAL export uses these as the stage ids \
                 instead of the .hkx filename; leave it blank otherwise. Not read by the native \
                 SLSB/FNIS writer or the behavior generator.",
            );
            widgets::styled_input(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut pos.event_name)
                        .hint_text(widgets::hint_text(ui, "e.g. MyPack_Vaginal_A1"))
                        .margin(egui::Margin::symmetric(
                            sizing::TEXT_EDIT_MARGIN_X,
                            sizing::TEXT_EDIT_MARGIN_Y,
                        ))
                        .desired_width(ui.available_width()),
                );
            });
        });
        // SOS Angle (same slider style as the offsets)
        cols[1].horizontal(|ui| {
            label_cell(
                ui,
                "SOS Angle",
                "Schlong (SOS) angle for this position, from -9 to 9.",
            );
            // Value is a single digit (-9..9): reserve a narrow number box; the rail fills the rest.
            let reserve = sizing::SOS_VALUE_BOX_W + ui.spacing().item_spacing.x;
            ui.spacing_mut().slider_width =
                (ui.available_width() - reserve).max(sizing::FURN_OFFSET_SLIDER_MIN_W);
            let mut schlong: i32 = pos.schlong as i32;
            if widgets::line_slider(ui, egui::Slider::new(&mut schlong, -9..=9)).changed() {
                pos.schlong = schlong.clamp(-9, 9) as i8;
            }
        });
    });

    // ---------------------------------- Row 2 ----------------------------------
    widgets::columns_with_gap(ui, sizing::COL_PAIR_GAP, |cols| {
        // Add Cum
        cols[0].horizontal(|ui| {
            label_cell(
                ui,
                "Add Cum",
                "Which acts this position should be treated as having \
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
                .find(|(v, _)| *v == pos.add_cum)
                .map(|(_, l)| *l)
                .unwrap_or("None");
            egui::ComboBox::from_id_salt(("add_cum", tab))
                .width(ui.available_width())
                .selected_text(current_label)
                .show_ui(ui, |ui| {
                    for (value, label) in ADD_CUM_OPTIONS {
                        ui.selectable_value(&mut pos.add_cum, value, label);
                    }
                });
        });
        // Open Mouth / Strap-on / Silent
        cols[1].horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing =
                egui::vec2(sizing::FURN_FLAGS_ITEM_SPACING.0, sizing::FORM_ROW_GAP);
            if chip_widgets::circle_chip(ui, pos.open_mouth, "Open Mouth", true).clicked() {
                pos.open_mouth = !pos.open_mouth;
            }
            if chip_widgets::circle_chip(ui, pos.strap_on, "Strap-on", true).clicked() {
                pos.strap_on = !pos.strap_on;
            }
            if chip_widgets::circle_chip(ui, pos.silent, "Silent", true).clicked() {
                pos.silent = !pos.silent;
            }
        });
    });
}
