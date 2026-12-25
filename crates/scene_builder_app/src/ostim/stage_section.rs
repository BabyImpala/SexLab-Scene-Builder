//! "Extra Fields" card: the SLAL-only fields, and the node and per-position keys only OStim reads,
//! kept in the stage's and positions' `ostim` maps. An OStim key that is not set is not written, so
//! OStim uses its own default.

use std::ops::RangeInclusive;

use egui::{RichText, Ui};
use scene_builder_core::project::ostim::export::nodes::stage_actions;
use scene_builder_core::project::ostim::expressions::ActionDefs;
use scene_builder_core::project::ostim::mapping::action::sync_action_tags;
use scene_builder_core::project::package::scene::position::Position;
use serde_json::{Map, Value};

use crate::ostim::actions_card::{ActionsCtx, actions_card, shift_expression_action};
use crate::stage_editor::header;
use crate::stage_editor::positions::form::{plain_box, section_box};
use crate::stage_editor::positions::section::tabbed_positions;
use crate::stage_editor::positions::slal::slal_position_form;
use crate::stage_editor::state::StageEditorState;
use crate::theme::{colors, sizing};
use crate::widgets::chips::chip;
use crate::widgets::{common, hkx_field, speed_field};

/// Keys with a control here, or driven by the rest of the form, the graph or export.
const STAGE_KEYS: [&str; 17] = [
    "id",
    "path",
    "external",
    "nav",
    "links",
    "name",
    "actors",
    "actions",
    "tags",
    "navigations",
    "destination",
    "length",
    "speeds",
    "noRandomSelection",
    "fadeOnEntry",
    "scaleOffsetWithFurniture",
    "defaultSpeed",
];
const POSITION_KEYS: [&str; 20] = [
    "type",
    "intendedSex",
    "scale",
    "offset",
    "noStrip",
    "sosBend",
    "tngBend",
    "tags",
    "feetOnGround",
    "singleSpeed",
    "animationIndex",
    "scaleHeight",
    "lookUp",
    "lookLeft",
    "lookDown",
    "lookRight",
    "expressionAction",
    "expressionOverride",
    "underlyingExpression",
    "requirements",
];

/// Expression keys held in the "More expression settings" block. It opens by itself when one is set.
const ADVANCED_EXPRESSION_KEYS: [&str; 6] = [
    "lookUp",
    "lookLeft",
    "lookDown",
    "lookRight",
    "expressionOverride",
    "expressionAction",
];

const SPEEDS_INFO: &str = "Speed 0 is the default step, at 1.0 playback unless changed. Alternatives \
are more steps of the same animation, each with its own playback speed. Step names are set \
automatically from the stage's events.";

/// Body of the collapsible "Extra Fields" card: sound and node fields on the left, the Speeds card
/// on the right, then Positions.
pub(crate) fn render_extra_section(ui: &mut Ui, state: &mut StageEditorState) {
    let fill = colors::palette(ui.visuals().dark_mode).tag_group.section_inner.wash;
    common::columns_with_gap(ui, sizing::SE_STAGE_COL_GAP, |cols| {
        plain_box(&mut cols[0], fill, |ui| {
            header::sound_row(ui, state);
            node_fields(ui, &mut state.draft.ostim);
        });
        render_speeds_section(&mut cols[1], state);
    });
    ui.add_space(sizing::FORM_CARD_GAP);

    // Actions belong to the stage, so their card sits above the position tabs.
    let names = state.ostim.action_defs.names();
    let count = state.draft.positions.len();
    let actions_before = stage_actions(&state.draft);
    let removed = actions_card(
        ui,
        ActionsCtx {
            names: &names,
            count,
            ostim: &mut state.draft.ostim,
        },
    );
    // Adding, removing or reassigning an action updates the position tags to match.
    let actions_after = stage_actions(&state.draft);
    if actions_after != actions_before {
        sync_action_tags(
            &mut state.draft.positions,
            &actions_before,
            &actions_after,
            &state.ostim.action_defs,
        );
    }
    // Actions removed from the stage shift the index that each position's expression follows.
    for &index in removed.iter().rev() {
        for position in &mut state.draft.positions {
            shift_expression_action(&mut position.ostim, index);
        }
    }
    ui.add_space(sizing::FORM_CARD_GAP);

    tabbed_positions(ui, state, |ui, state, tab| {
        let sets = &state.ostim.expression_sets;
        let actions = stage_actions(&state.draft);
        let faces = &state.ostim.expression_actions;
        let defs = &state.ostim.action_defs;
        let position = &mut state.draft.positions[tab];
        slal_position_form(ui, position, tab);
        ui.separator();
        ui.push_id(("ostim_position", tab), |ui| {
            position_fields(ui, position, tab, sets, &actions, faces, defs);
        });
    });
}

fn node_fields(ui: &mut Ui, map: &mut Map<String, Value>) {
    ui.spacing_mut().item_spacing.y = sizing::FORM_ROW_GAP;
    if let Some(next) = map.get("destination").and_then(Value::as_str) {
        ui.label(format!("Transition to: {next}"))
            .on_hover_text("Draw a different link from this stage in the graph to change it.");
    }

    toggles(ui, |ui| {
        toggle(
            ui,
            map,
            "fadeOnEntry",
            "Fade In",
            "Fades the screen to black when a thread enters this node.\nWhat it's for: hiding a hard cut, such as a big change in position or furniture.\nHow OStim handles it: applied when navigating into or warping to this node. The MCM auto-mode fade option can fade every entry regardless of this setting.\nDefault: off.",
        );
        toggle(
            ui,
            map,
            "scaleOffsetWithFurniture",
            "Scale Offset With Furniture",
            "Multiplies this node's actor offsets by the furniture's scale.\nWhat it's for: keeping positions correct on furniture that is scaled up or down.\nHow OStim handles it: when on, each actor's offset is multiplied by the furniture scale before it is applied. When off, offsets are used as written.\nDefault: off.",
        );
    });
    preserved(ui, map, &STAGE_KEYS);
}

/// The default speed index: OStim's `defaultSpeed`, counted from 0 when not set.
fn default_speed(map: &Map<String, Value>) -> usize {
    map.get("defaultSpeed").and_then(Value::as_i64).unwrap_or(0).max(0) as usize
}

/// Stores the default speed index. Speed 0 is OStim's default, so it is not written.
fn set_default(map: &mut Map<String, Value>, index: usize) {
    if index == 0 {
        map.remove("defaultSpeed");
    } else {
        map.insert("defaultSpeed".into(), Value::from(index as i64));
    }
}

/// The stage-level Speeds card: the speed steps, one row each.
pub(crate) fn render_speeds_section(ui: &mut Ui, state: &mut StageEditorState) {
    section_box(ui, "Speed Steps", Some(SPEEDS_INFO), true, None, |ui| {
        alternative_speeds(ui, &mut state.draft.ostim);
    });
}

/// Speed steps, one row each, laid out like the .hkx rows. Row 0 has the `+` on the right that adds
/// a step; each alternative has a `+` marker on the left and a ✕ on the right that removes it. DEF
/// shows only when there is more than one step.
fn alternative_speeds(ui: &mut Ui, map: &mut Map<String, Value>) {
    ui.spacing_mut().item_spacing.y = sizing::FORM_ROW_GAP;
    let before = map
        .get("speeds")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut speeds = before.clone();
    if speeds.is_empty() {
        speeds.push(Value::Object(Map::new()));
    }
    let several = speeds.len() > 1;
    let before_default = default_speed(map);
    let mut default = before_default;
    let mut add = false;
    let mut remove = None;
    let mut make_default = None;
    for (index, speed) in speeds.iter_mut().enumerate() {
        let Some(speed) = speed.as_object_mut() else {
            continue;
        };
        ui.push_id(index, |ui| {
            ui.horizontal(|ui| {
                let h = hkx_field::field_height(ui);
                ui.set_height(h);
                if index > 0 {
                    // Marks this as a further step, like the chained events of a position.
                    ui.label("+");
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if index == 0 {
                        if ui
                            .add_sized(egui::vec2(h, h), egui::Button::new("+"))
                            .on_hover_text("Adds a speed step, 0.5 faster than the last one.")
                            .clicked()
                        {
                            add = true;
                        }
                    } else if ui
                        .add_sized(egui::vec2(h, h), egui::Button::new("\u{2715}"))
                        .on_hover_text("Remove speed")
                        .clicked()
                    {
                        remove = Some(index);
                    }
                    let mut playback =
                        speed.get("playbackSpeed").and_then(Value::as_f64).unwrap_or(1.0);
                    let before_playback = playback;
                    let def = several.then_some(default == index);
                    // OStim needs no order: steps are often different clips at the same speed.
                    if speed_field::speed_field(ui, &mut playback, def, 0.1) {
                        make_default = Some(index);
                    }
                    if playback != before_playback {
                        // A blank step stays blank, so it can still be dropped.
                        let label = speed.get("displaySpeed").and_then(Value::as_f64);
                        // A display speed that differs from the playback speed is the author's.
                        if label.map_or(speed.contains_key("animation"), |l| l == before_playback) {
                            speed.insert("displaySpeed".into(), json_number(playback, false));
                        }
                        // 1.0 is OStim's default, so it is not written.
                        if playback == 1.0 {
                            speed.remove("playbackSpeed");
                        } else {
                            speed.insert("playbackSpeed".into(), json_number(playback, false));
                        }
                    }
                });
            });
        });
    }
    if let Some(index) = remove {
        speeds.remove(index);
        // The default stays on the same step; removing it falls back to step 0.
        if index == default {
            default = 0;
        } else if index < default {
            default -= 1;
        }
    }
    if let Some(index) = make_default {
        default = index;
    }
    if add {
        // Each new step is half a step faster than the one before it, up to 5.0.
        let last = speeds
            .last()
            .and_then(|step| step.get("playbackSpeed"))
            .and_then(Value::as_f64)
            .unwrap_or(1.0);
        let mut step = Map::new();
        step.insert(
            "playbackSpeed".into(),
            json_number((last + 0.5).min(5.0), false),
        );
        step.insert("displaySpeed".into(), step["playbackSpeed"].clone());
        speeds.push(Value::Object(step));
    }
    let only_blank = speeds.len() == 1 && speeds[0].as_object().is_some_and(Map::is_empty);
    if only_blank {
        map.remove("speeds");
    } else if speeds != before {
        map.insert("speeds".into(), Value::Array(speeds));
    }
    if default != before_default {
        set_default(map, default);
    }
}

/// The position's fields in two columns: Body (scale and flags) on the left, Expressions on the right.
fn position_fields(
    ui: &mut Ui,
    position: &mut Position,
    actor: usize,
    sets: &[String],
    actions: &[Value],
    faces: &[(String, bool)],
    defs: &ActionDefs,
) {
    common::assert_fill_width(ui);
    ui.spacing_mut().item_spacing.y = sizing::FORM_ROW_GAP;
    // One label width for both columns, so the controls beside them are equal.
    let label_w = common::label_width(
        ui,
        &[
            "Scale Height",
            "Look Up",
            "Look Right",
            "Expression Action",
            "Expression Override",
            "Underlying Expression",
        ],
    );

    let feet_default = position.has_custom_tag("standing") || position.has_custom_tag("squatting");
    common::columns_with_gap(ui, sizing::SE_STAGE_COL_GAP, |cols| {
        let ui = &mut cols[0];
        section_box(ui, "Body", None, true, None, |ui| {
            scale_height(ui, &mut position.ostim, label_w);
            toggles(ui, |ui| {
                toggle_default(
                    ui,
                    &mut position.ostim,
                    "feetOnGround",
                    "Feet On Ground",
                    "Removes the high heel effect on this actor.\nWhat it's for: keeping the pose correct when the actor is standing on the floor in heels.\nHow OStim handles it: when on, the heel offset is removed. When off, heels are applied.\nDefault: on when this position's tags include standing or squatting, off otherwise. The chip shows that default until you set it. OStim reads the same tags at runtime.",
                    feet_default,
                );
                toggle(
                    ui,
                    &mut position.ostim,
                    "singleSpeed",
                    "Single Speed",
                    "Keeps this actor on the first speed's clip.\nWhat it's for: a position that should stay on the same clip while the others change speed.\nHow OStim handles it: when the speed changes, this actor plays speed 0's animation instead.\nDefault: off.",
                );
            });
        });

        section_box(&mut cols[1], "Expressions", None, true, None, |ui| {
            ui.spacing_mut().item_spacing.y = sizing::FORM_ROW_GAP;
            let map = &mut position.ostim;
            layer(ui, "Resting face");
            expression(
                ui,
                map,
                "underlyingExpression",
                label_w,
                "Underlying Expression",
                sets,
                "None",
            );
            merge_look(map, "lookUp", "lookDown");
            merge_look(map, "lookLeft", "lookRight");
            let advanced = ADVANCED_EXPRESSION_KEYS.iter().any(|key| map.contains_key(*key));
            egui::CollapsingHeader::new("More expression settings")
                .id_salt(("expression_more", actor))
                .default_open(advanced)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = sizing::FORM_ROW_GAP;
                    expression_action(ui, map, label_w, actor, actions, faces, defs);
                    layer(ui, "Looking");
                    number(
                        ui,
                        map,
                        "lookUp",
                        (
                            label_w,
                            "Look Up",
                            "Eye look up or down. Negative looks down.\nReplaces the resting face's eye direction.\nDefault: not set. A stored 0 holds the eyes centred; right-click to remove it.",
                        ),
                        Number::new(0.0, -100.0..=100.0, 0),
                    );
                    number(
                        ui,
                        map,
                        "lookLeft",
                        (
                            label_w,
                            "Look Right",
                            "Eye look right or left. Positive looks right, negative looks left.\nReplaces the resting face's eye direction.\nDefault: not set. A stored 0 holds the eyes centred; right-click to remove it.",
                        ),
                        Number::new(0.0, -100.0..=100.0, 0).mirrored(),
                    );
                    layer(ui, "Mouth override");
                    expression(
                        ui,
                        map,
                        "expressionOverride",
                        label_w,
                        "Expression Override",
                        sets,
                        &automatic_mouth(actor, actions, defs),
                    );
                });
        });
    });
    preserved(ui, &position.ostim, &POSITION_KEYS);
}

/// A height in game units, not a multiplier, so it is typed rather than slid.
fn scale_height(ui: &mut Ui, map: &mut Map<String, Value>, label_w: f32) {
    let mut value = map.get("scaleHeight").and_then(Value::as_f64).unwrap_or(120.748);
    ui.horizontal(|ui| {
        common::label_cell(
            ui,
            label_w,
            "Scale Height",
            "Height the actor's scale is adjusted against, in game units. Not a multiplier.\nWhat it's for: when heels are worn, the scale is adjusted by the heel height relative to this value.\nHow OStim handles it: used only when the actor has a heel offset and heels are not removed (see Feet On Ground). The scale is multiplied by scaleHeight divided by (scaleHeight plus heel offset).\nDefault: 120.748. Right-click to reset.",
        );
        let drag = egui::DragValue::new(&mut value).speed(0.1).max_decimals(3);
        let size = egui::vec2(
            sizing::FURN_OFFSET_VALUE_BOX_W,
            ui.spacing().interact_size.y,
        );
        let response = ui.add_sized(size, drag);
        if response.secondary_clicked() {
            map.remove("scaleHeight");
        } else if response.changed() {
            map.insert("scaleHeight".into(), json_number(value, false));
        }
    });
}

/// A wrapping row of toggle chips, spaced like the other chip rows.
fn toggles(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing =
            egui::vec2(sizing::FURN_FLAGS_ITEM_SPACING.0, sizing::FORM_ROW_GAP);
        add(ui);
    });
}

/// `toggle_default` shows `default` while the key is not set, and writes the opposite on click.
fn toggle_default(
    ui: &mut Ui,
    map: &mut Map<String, Value>,
    key: &str,
    label: &str,
    hint: &str,
    default: bool,
) {
    let on = map.get(key).and_then(Value::as_bool).unwrap_or(default);
    if chip::circle_chip(ui, on, label, true).on_hover_text(hint).clicked() {
        map.insert(key.into(), (!on).into());
    }
}

/// An on/off key. A key that is not set shows as off; clicking writes true or false.
fn toggle(ui: &mut Ui, map: &mut Map<String, Value>, key: &str, label: &str, hint: &str) {
    let on = map.get(key).and_then(Value::as_bool).unwrap_or(false);
    if chip::circle_chip(ui, on, label, true).on_hover_text(hint).clicked() {
        map.insert(key.into(), (!on).into());
    }
}

/// What a number slider shows and allows. Typed values may go past the range.
struct Number {
    default: f64,
    range: RangeInclusive<f64>,
    decimals: usize,
    mirrored: bool,
}

impl Number {
    fn new(default: f64, range: RangeInclusive<f64>, decimals: usize) -> Self {
        Self {
            default,
            range,
            decimals,
            mirrored: false,
        }
    }

    /// The form shows the negated stored value.
    fn mirrored(mut self) -> Self {
        self.mirrored = true;
        self
    }
}

/// A labelled slider. It shows OStim's default until moved; right-click removes the key again.
fn number(
    ui: &mut Ui,
    map: &mut Map<String, Value>,
    key: &str,
    (label_w, label, hint): (f32, &str, &str),
    spec: Number,
) {
    let sign = if spec.mirrored { -1.0 } else { 1.0 };
    let mut value = map
        .get(key)
        .and_then(Value::as_f64)
        .map_or(spec.default, |stored| stored * sign);
    ui.horizontal(|ui| {
        let tip = format!("{hint}\nRight-click the slider to reset to OStim's default.");
        common::label_cell(ui, label_w, label, &tip);
        ui.spacing_mut().interact_size.x = sizing::FURN_OFFSET_VALUE_BOX_W;
        let reserve = sizing::FURN_OFFSET_VALUE_BOX_W + ui.spacing().item_spacing.x;
        ui.spacing_mut().slider_width =
            (ui.available_width() - reserve).max(sizing::FURN_OFFSET_SLIDER_MIN_W);
        let mut slider = egui::Slider::new(&mut value, spec.range)
            .clamping(egui::SliderClamping::Never)
            .max_decimals(spec.decimals);
        if spec.decimals == 0 {
            slider = slider.step_by(1.0);
        }
        let response = common::line_slider(ui, slider);
        if response.secondary_clicked() {
            map.remove(key);
        } else if response.changed() {
            map.insert(key.into(), json_number(value * sign, spec.decimals == 0));
        }
    });
}

/// Whole values stay integers.
fn json_number(value: f64, whole: bool) -> Value {
    if whole || value.fract() == 0.0 {
        Value::from(value.round() as i64)
    } else {
        Value::from(value)
    }
}

/// OStim also reads the opposite key with the sign flipped, when `key` is not set.
fn merge_look(map: &mut Map<String, Value>, key: &str, opposite: &str) {
    if map.contains_key(key) {
        return;
    }
    // Read as a float too: a fractional lookDown was silently left behind before.
    if let Some(value) = map.get(opposite).and_then(Value::as_f64) {
        map.remove(opposite);
        map.insert(key.into(), json_number(-value, false));
    }
}

/// The mouth override OStim takes from the stage's actions when none is set.
fn automatic_mouth(actor: usize, actions: &[Value], defs: &ActionDefs) -> String {
    let set = actions.iter().find_map(|action| {
        let name = action.get("type").and_then(Value::as_str)?;
        let first = action.get("actor").and_then(Value::as_u64).unwrap_or(0);
        ["actor", "target", "performer"]
            .iter()
            .enumerate()
            .find_map(|(role, key)| {
                let index = action.get(*key).and_then(Value::as_u64).unwrap_or(first);
                (index == actor as u64).then(|| defs.mouth_override(name, role))?
            })
    });
    set.map_or("None".to_string(), |set| format!("Automatic ({set})"))
}

/// A heading for one of OStim's expression layers.
fn layer(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).weak()).on_hover_text(
        "OStim layers faces: resting face, looking, moan and climax events, then mouth override.\nA higher layer replaces only the parts of the face it sets. Events play on their own.",
    );
}

/// The stage action the resting face follows, picked by name and stored as the action's index.
/// Unset, OStim takes the first action with a face for this actor, as target before actor.
fn expression_action(
    ui: &mut Ui,
    map: &mut Map<String, Value>,
    label_w: f32,
    actor: usize,
    actions: &[Value],
    faces: &[(String, bool)],
    defs: &ActionDefs,
) {
    let role = |action: &Value, key: &str| action.get(key).and_then(Value::as_u64);
    let name = |action: &Value| {
        action
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or("unnamed")
            .to_string()
    };
    let has_face = |action: &Value| {
        let kind = defs.canonical(&name(action));
        let is_actor = role(action, "actor").unwrap_or(0) == actor as u64;
        let is_target =
            role(action, "target").or(role(action, "actor")).unwrap_or(0) == actor as u64;
        faces.iter().any(|(face, target)| {
            defs.canonical(face) == kind && if *target { is_target } else { is_actor }
        })
    };
    let choices: Vec<(usize, String)> = actions
        .iter()
        .enumerate()
        .filter(|(_, action)| has_face(action))
        .map(|(index, action)| (index, name(action)))
        .collect();
    // The dropdown is "Automatic" plus one entry per choice: with no choice there is nothing to pick.
    // A stored index still shows, so it can be cleared.
    let stored_index = map.get("expressionAction").and_then(Value::as_i64);
    if choices.is_empty() && stored_index.is_none() {
        return;
    }
    let automatic = match choices.first() {
        Some((_, first)) => format!("Automatic ({first})"),
        None => "Automatic (default)".to_string(),
    };
    let stored = map
        .get("expressionAction")
        .and_then(Value::as_i64)
        .filter(|i| *i >= 0);
    let selected = match stored {
        None => automatic.clone(),
        Some(index) => choices
            .iter()
            .find(|(i, _)| *i as i64 == index)
            .map_or("No face for this position".to_string(), |(_, n)| n.clone()),
    };
    ui.horizontal(|ui| {
        common::label_cell(
            ui,
            label_w,
            "Expression Action",
            "Stage action the resting face follows.\nAutomatic: the first stage action that has a face for this position.\nAn Underlying Expression set takes priority over this.",
        );
        egui::ComboBox::from_id_salt("expressionAction")
            .selected_text(selected)
            .width(ui.available_width())
            .show_ui(ui, |ui| {
                if ui.selectable_label(stored.is_none(), automatic).clicked() {
                    map.remove("expressionAction");
                }
                for (index, action) in &choices {
                    let picked = stored == Some(*index as i64);
                    if ui.selectable_label(picked, action).clicked() {
                        map.insert("expressionAction".into(), (*index as i64).into());
                    }
                }
            });
    });
    if choices.is_empty() {
        ui.label(RichText::new("No stage action has a face for this position.").weak());
    }
}

/// An expression set name: typed, with the known sets suggested below the field.
fn expression(
    ui: &mut Ui,
    map: &mut Map<String, Value>,
    key: &str,
    label_w: f32,
    label: &str,
    sets: &[String],
    empty: &str,
) {
    let mut value = map.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let original = value.clone();
    // OStim treats set names as case-insensitive, so match them that way too.
    let unknown = !value.is_empty() && !sets.iter().any(|s| s.eq_ignore_ascii_case(&value));
    ui.horizontal(|ui| {
        let tip = match key {
            "expressionOverride" => "Name of an expression set picked for this actor's face.\nWhat it's for: a fixed face for this position, whatever the action is.\nHow OStim handles it: used before action-based overrides. If the name matches no set, OStim falls back to the action's expressions.\nDefault: none (empty).",
            _ => "Name of the base expression set for this actor's face.\nWhat it's for: a resting face under the event and action expressions.\nHow OStim handles it: checked first. If the name matches no set, OStim uses Expression Action, then the stage's actions, then the default set.\nDefault: none (empty).",
        };
        common::label_cell(ui, label_w, label, tip);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if unknown {
                ui.label(RichText::new("Unknown set").weak())
                    .on_hover_text("Not a set of this pack or OStim. Another mod may define it.");
            }
            common::styled_input(ui, |ui| {
                let field = ui.add(
                    egui::TextEdit::singleline(&mut value)
                        .id_salt(key)
                        .hint_text(empty)
                        .margin(egui::Margin::symmetric(
                            sizing::TEXT_EDIT_MARGIN_X,
                            sizing::TEXT_EDIT_MARGIN_Y,
                        ))
                        .desired_width(ui.available_width()),
                );
                suggest_sets(ui, &field, &mut value, sets);
            });
        });
    });
    if value != original {
        if value.is_empty() {
            map.remove(key);
        } else {
            map.insert(key.into(), value.to_ascii_lowercase().into());
        }
    }
}

fn suggest_sets(ui: &Ui, field: &egui::Response, value: &mut String, sets: &[String]) {
    let popup_id = field.id.with("suggest");
    if field.gained_focus() || field.clicked() || field.changed() {
        egui::Popup::open_id(ui.ctx(), popup_id);
    }
    if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    if !egui::Popup::is_id_open(ui.ctx(), popup_id) {
        return;
    }
    // A complete name lists every set again, so another one can be picked.
    let mut query = value.to_ascii_lowercase();
    if sets.iter().any(|s| s.eq_ignore_ascii_case(&query)) {
        query.clear();
    }
    let matches: Vec<&String> = sets
        .iter()
        .filter(|s| s.to_ascii_lowercase().contains(&query))
        .collect();
    if matches.is_empty() {
        egui::Popup::close_id(ui.ctx(), popup_id);
        return;
    }
    egui::Popup::from_response(field)
        .id(popup_id)
        .open_memory(None)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(field.rect.width());
            egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                for name in matches {
                    if ui.selectable_label(value.eq_ignore_ascii_case(name), name).clicked() {
                        *value = name.clone();
                        egui::Popup::close_id(ui.ctx(), popup_id);
                    }
                }
            });
        });
}

/// How many other keys the map holds; export writes them back untouched.
fn preserved(ui: &mut Ui, map: &Map<String, Value>, known: &[&str]) {
    let others: Vec<&str> = map
        .keys()
        .map(String::as_str)
        .filter(|key| !known.contains(key))
        .collect();
    if !others.is_empty() {
        ui.label(RichText::new(format!("{} other OStim key(s) preserved", others.len())).weak())
            .on_hover_text(format!(
                "{}\nExport writes these back unchanged.",
                others.join(", ")
            ));
    }
}
