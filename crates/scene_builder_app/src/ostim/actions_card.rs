//! "Actions" card: the stage's OStim actions. An action belongs to the stage, and its actor,
//! target and performer each point at one of the stage's positions.

use egui::{RichText, Ui};
use serde_json::{Map, Value};

use crate::catalog::tags::TagGroup;
use crate::stage_editor::positions::form::section_box;
use crate::theme::sizing;
use crate::widgets::chips::chip;

const ACTIONS_INFO: &str = "OStim actions for this stage. Each action has an actor, a target and a \
performer, and each of them is one of the positions. Removing an action removes it from the stage.";

/// What the card reads and writes: the action names the pack and library define, the number of
/// positions, and the stage's `ostim` map, which holds `actions`.
pub(crate) struct ActionsCtx<'a> {
    pub names: &'a [String],
    pub count: usize,
    pub ostim: &'a mut Map<String, Value>,
}

/// The position holding `key`; OStim reads a missing actor as 0, and a missing target or performer
/// as the actor.
fn role(action: &Value, key: &str) -> usize {
    action
        .get(key)
        .or_else(|| action.get("actor"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize
}

fn kind(action: &Value) -> &str {
    action.get("type").and_then(Value::as_str).unwrap_or("unnamed")
}

/// Renders the card and writes its edits to the stage's `actions`. Returns the indices of the
/// removed actions, ascending, so the caller can shift each position's `expressionAction`.
pub(crate) fn actions_card(ui: &mut Ui, ctx: ActionsCtx<'_>) -> Vec<usize> {
    let ActionsCtx {
        names,
        count,
        ostim,
    } = ctx;
    let mut actions = ostim
        .get("actions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let before = actions.clone();
    let mut remove: Vec<usize> = Vec::new();

    section_box(ui, "Actions", Some(ACTIONS_INFO), true, None, |ui| {
        add_flyout(ui, count, names, &mut actions, &mut remove);
        let dark = ui.visuals().dark_mode;
        for (index, action) in actions.iter_mut().enumerate() {
            ui.push_id(("action_row", index), |ui| {
                ui.horizontal(|ui| {
                    let width = ui.available_width();
                    if chip::applied_tag_chip(
                        ui,
                        kind(action),
                        TagGroup::PosCustom,
                        dark,
                        width,
                        "",
                    ) {
                        remove.push(index);
                    }
                    role_pickers(ui, index, count, action);
                });
            });
        }
    });

    remove.sort_unstable();
    remove.dedup();
    for &index in remove.iter().rev() {
        actions.remove(index);
    }
    if actions != before {
        if actions.is_empty() {
            ostim.remove("actions");
        } else {
            ostim.insert("actions".into(), Value::Array(actions));
        }
    }
    remove
}

/// `expressionAction` is an index into the stage's actions, so it follows a removal.
pub(crate) fn shift_expression_action(map: &mut Map<String, Value>, removed: usize) {
    let Some(index) = map.get("expressionAction").and_then(Value::as_u64) else {
        return;
    };
    if index == removed as u64 {
        map.remove("expressionAction");
    } else if index > removed as u64 {
        map.insert("expressionAction".into(), (index - 1).into());
    }
}

/// Actor, Target and Performer, each a label and a dropdown, in the row after the action chip.
/// The dropdowns share whatever width the chip leaves.
fn role_pickers(ui: &mut Ui, index: usize, count: usize, action: &mut Value) {
    let all: Vec<usize> = (0..count).collect();
    let roles = [
        ("actor", "Actor"),
        ("target", "Target"),
        ("performer", "Performer"),
    ];
    const LABEL_W: f32 = 62.0;
    let gap = ui.spacing().item_spacing.x;
    let combo_w = ((ui.available_width() - roles.len() as f32 * (LABEL_W + gap))
        / roles.len() as f32)
        .max(80.0);
    for (key, label) in roles {
        let current = role(action, key);
        let options = if key == "performer" {
            vec![role(action, "actor"), role(action, "target")]
        } else {
            all.clone()
        };
        let mut picked = current;
        ui.label(RichText::new(label).weak());
        egui::ComboBox::from_id_salt(("action_role", index, key))
            .selected_text(format!("Position {}", current + 1))
            .width(combo_w)
            .show_ui(ui, |ui| {
                for slot in options {
                    ui.selectable_value(&mut picked, slot, format!("Position {}", slot + 1));
                }
            });
        if picked != current {
            action[key] = (picked as u64).into();
            let performer = role(action, "performer");
            if performer != role(action, "actor") && performer != role(action, "target") {
                action["performer"] = (role(action, "actor") as u64).into();
            }
        }
    }
}

/// "Add Action" button and its flyout of every action the library and pack define. An action that
/// is already on the stage shows as on; clicking it removes every copy.
fn add_flyout(
    ui: &mut Ui,
    count: usize,
    names: &[String],
    actions: &mut Vec<Value>,
    remove: &mut Vec<usize>,
) {
    let width = ui.available_width();
    let button = ui.add_sized(
        [width, sizing::TAG_ADD_BTN_H],
        egui::Button::new("+  Add Action"),
    );
    let search_id = ui.scope_id().with("action_search");
    egui::Popup::from_toggle_button_response(&button)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(width)
        .show(|ui| {
            ui.set_max_width(width);
            if names.is_empty() {
                ui.label("No OStim actions found. Set the OStim folder in Preferences > OStim.");
                return;
            }
            let mut search: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
            ui.add(
                egui::TextEdit::singleline(&mut search)
                    .hint_text("Search actions")
                    .desired_width(width),
            );
            let filter = search.trim().to_lowercase();
            ui.data_mut(|d| d.insert_temp(search_id, search));
            let dark = ui.visuals().dark_mode;
            egui::ScrollArea::vertical().max_height(240.0).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for name in names.iter().filter(|n| n.contains(&filter)) {
                        let applied: Vec<usize> = (0..actions.len())
                            .filter(|&i| kind(&actions[i]).eq_ignore_ascii_case(name))
                            .collect();
                        let on = !applied.is_empty();
                        let chip = chip::picker_tag_chip(
                            ui,
                            name,
                            on,
                            TagGroup::PosCustom,
                            dark,
                            width,
                            "",
                        );
                        if !chip.clicked() {
                            continue;
                        }
                        if on {
                            remove.extend(applied);
                        } else {
                            // Actor is the first position; target is the second when there is one.
                            let target = if count > 1 { 1 } else { 0 };
                            actions.push(serde_json::json!({
                                "type": name,
                                "actor": 0,
                                "target": target,
                                "performer": 0,
                            }));
                        }
                    }
                });
            });
        });
}
