//! Editing the button of a graph link: the label, priority, icon and border an OStim navigation
//! carries. They are kept on the link's first button in `Stage.ostim`, which export writes back.

use serde_json::{Map, Value};

use super::nav::{Button, DeclaredBy, Direction, ExternalLink, LinkEnd, StageNav};
use crate::definitions::NanoID;
use crate::project::package::scene::stage::Stage;

/// The editable part of a link's button. An empty field is not written.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LinkMeta {
    pub description: String,
    pub priority: Option<i64>,
    pub icon: String,
    pub border: String,
}

impl LinkMeta {
    /// What the link from `stage` to `to` carries now. Empty when it has no button.
    pub fn read(stage: &Stage, to: &NanoID) -> Self {
        let Ok(nav) = StageNav::read(&stage.ostim) else {
            return Self::default();
        };
        let Some(button) = nav.nav.get(to).and_then(|link| link.buttons.first()) else {
            return Self::default();
        };
        Self::from_map(&button.meta)
    }

    /// What a link to another scene carries.
    pub fn of_link(link: &ExternalLink) -> Self {
        Self::from_map(&link.button.meta)
    }

    fn from_map(meta: &Map<String, Value>) -> Self {
        Self {
            description: text(meta, "description"),
            priority: meta.get("priority").and_then(Value::as_i64),
            icon: text(meta, "icon"),
            border: text(meta, "border"),
        }
    }

    /// Sets the four fields on a button's keys. An empty field removes its key.
    fn apply(&self, meta: &mut Map<String, Value>) {
        set_text(meta, "description", &self.description);
        match self.priority {
            Some(priority) => {
                meta.insert("priority".into(), priority.into());
            }
            None => {
                meta.remove("priority");
            }
        }
        set_text(meta, "icon", &self.icon);
        set_text(meta, "border", &clean_border(&self.border));
    }

    /// Writes the fields onto the link's first button, adding one declared in the stage's own file
    /// when the link has none. Other keys of the button stay. When nothing is left on a button
    /// that was only holding these fields, the button goes, and export gives the link its defaults.
    pub fn write(&self, stage: &mut Stage, to: &NanoID) -> serde_json::Result<()> {
        let mut nav = StageNav::read(&stage.ostim)?;
        let link = nav.nav.entry(to.clone()).or_default();
        if link.buttons.is_empty() {
            link.buttons.push(Button {
                declared_by: DeclaredBy::Own,
                meta: Map::new(),
            });
        }
        let button = &mut link.buttons[0];
        self.apply(&mut button.meta);
        if button.meta.is_empty() && button.declared_by == DeclaredBy::Own {
            link.buttons.remove(0);
        }
        if link.buttons.is_empty() && link.auto.is_empty() {
            nav.nav.shift_remove(to);
        }
        nav.write(&mut stage.ostim)
    }
}

/// The links that leave `stage` for another scene, with their place in the stored list.
pub fn outgoing_links(stage: &Stage) -> Vec<(usize, ExternalLink)> {
    StageNav::read(&stage.ostim)
        .map(|nav| {
            nav.links
                .into_iter()
                .enumerate()
                .filter(|(_, link)| link.direction == Direction::Out)
                .collect()
        })
        .unwrap_or_default()
}

/// Links `stage` to a stage of another scene. A second link to the same stage is not added.
pub fn add_link(stage: &mut Stage, to: &NanoID, meta: &LinkMeta) -> serde_json::Result<()> {
    let mut nav = StageNav::read(&stage.ostim)?;
    let end = LinkEnd::Stage(to.clone());
    if !nav
        .links
        .iter()
        .any(|l| l.direction == Direction::Out && l.end == end)
    {
        let mut button = Button {
            declared_by: DeclaredBy::Own,
            meta: Map::new(),
        };
        meta.apply(&mut button.meta);
        nav.links.push(ExternalLink {
            direction: Direction::Out,
            end,
            button,
        });
    }
    nav.write(&mut stage.ostim)
}

pub fn write_link(stage: &mut Stage, index: usize, meta: &LinkMeta) -> serde_json::Result<()> {
    let mut nav = StageNav::read(&stage.ostim)?;
    if let Some(link) = nav.links.get_mut(index) {
        meta.apply(&mut link.button.meta);
    }
    nav.write(&mut stage.ostim)
}

pub fn remove_link(stage: &mut Stage, index: usize) -> serde_json::Result<()> {
    let mut nav = StageNav::read(&stage.ostim)?;
    if index < nav.links.len() {
        nav.links.remove(index);
    }
    nav.write(&mut stage.ostim)
}

/// A copied stage is a new OStim node: it must not keep the original's id, file or links.
pub fn detach_copy(stage: &mut Stage) {
    for key in ["id", "path", "nav", "links"] {
        stage.ostim.remove(key);
    }
    for pos in &mut stage.positions {
        pos.slal_opts.event_name.clear();
    }
}

/// Gives a link to `new` the button data of the link to `old`, for a link rerouted through an
/// inserted stage. The old entry stays, so undoing the graph change finds it again.
pub fn copy_link_data(stage: &mut Stage, old: &NanoID, new: &NanoID) -> serde_json::Result<()> {
    let mut nav = StageNav::read(&stage.ostim)?;
    let Some(link) = nav.nav.get(old).cloned() else {
        return Ok(());
    };
    nav.nav.insert(new.clone(), link);
    nav.write(&mut stage.ostim)
}

/// Points an unresolved link at the stage of this project it names.
pub fn resolve_link(stage: &mut Stage, index: usize, to: &NanoID) -> serde_json::Result<()> {
    let mut nav = StageNav::read(&stage.ostim)?;
    if let Some(link) = nav.links.get_mut(index) {
        link.end = LinkEnd::Stage(to.clone());
    }
    nav.write(&mut stage.ostim)
}

/// A border is a hex colour without `#`, up to 8 digits.
pub fn clean_border(raw: &str) -> String {
    raw.trim_start_matches('#')
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(8)
        .collect()
}

fn text(meta: &Map<String, Value>, key: &str) -> String {
    meta.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn set_text(meta: &mut Map<String, Value>, key: &str, value: &str) {
    if value.is_empty() {
        meta.remove(key);
    } else {
        meta.insert(key.into(), value.into());
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/project/ostim/nav_edit.rs"]
mod tests;
