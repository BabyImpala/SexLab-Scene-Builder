//! OStim data kept in the `ostim` maps of the project model, and the model methods that read it.

use std::collections::HashMap;

use serde_json::{Map, Value};

use super::nav::looks_like_return;
use crate::definitions::{NanoID, Node};
use crate::project::package::Package;
use crate::project::package::scene::Scene;
use crate::project::package::scene::position::Position;
use crate::project::package::scene::stage::Stage;

impl Package {
    /// Whether the package carries pack-level OStim data, as imported packs do.
    pub fn has_ostim_data(&self) -> bool {
        !self.ostim.is_empty()
    }

    /// Sets the OStim node ids that lead into every scene. An empty list changes nothing.
    pub fn set_ostim_entry_nodes(&mut self, entries: &[String]) {
        if entries.is_empty() {
            return;
        }
        for scene in self.scenes.values_mut() {
            scene.ostim.insert("entry_nodes".into(), entries.to_vec().into());
        }
    }

    /// Older projects stored the source pack's text files; they are read live now.
    pub(crate) fn drop_stored_ostim_assets(&mut self) {
        self.ostim.remove("assets");
    }

    /// Adds the OStim data of an absorbed package. Keys already here are kept.
    pub(crate) fn absorb_ostim(&mut self, other: Map<String, Value>) {
        for (key, value) in other {
            self.ostim.entry(key).or_insert(value);
        }
    }
}

impl Scene {
    /// The graph as written to `.slr`: OStim return links are left out, the project keeps them.
    pub(crate) fn registry_graph(&self) -> HashMap<NanoID, Node> {
        self.graph
            .iter()
            .map(|(id, node)| {
                let mut node = node.clone();
                node.dest.retain(|dest| !self.is_return_link(id, dest));
                (id.clone(), node)
            })
            .collect()
    }

    /// Whether every OStim button from `from` to `to` is a return.
    fn is_return_link(&self, from: &NanoID, to: &NanoID) -> bool {
        let buttons = self
            .get_stage(from)
            .and_then(|stage| stage.ostim.get("nav"))
            .and_then(|nav| nav.get(to.0.as_str()))
            .and_then(|link| link.get("buttons"))
            .and_then(Value::as_array);
        buttons.is_some_and(|buttons| {
            !buttons.is_empty()
                && buttons.iter().all(|button| {
                    button
                        .get("meta")
                        .and_then(Value::as_object)
                        .is_some_and(looks_like_return)
                })
        })
    }
}

impl Stage {
    /// The OStim node id, which is the Stage ID.
    pub fn ostim_id(&self) -> Option<&str> {
        self.ostim.get("id").and_then(Value::as_str)
    }

    /// An empty `id` removes it.
    pub fn set_ostim_id(&mut self, id: &str) {
        if id.is_empty() {
            self.ostim.remove("id");
        } else {
            self.ostim.insert("id".into(), id.into());
        }
    }

    /// An imported OStim node has its own name, and its nav text is a button label.
    pub fn has_own_ostim_name(&self) -> bool {
        self.ostim.contains_key("path")
    }

    /// Whether the node moves on to a destination by itself.
    pub fn is_ostim_transition(&self) -> bool {
        self.ostim
            .get("destination")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
    }

    /// Number of navigations that leave the scene.
    pub fn ostim_outbound_links(&self) -> usize {
        self.ostim.get("links").and_then(Value::as_array).map_or(0, |links| {
            links.iter().filter(|l| l["direction"] == "out").count()
        })
    }

    /// Playback speed of the default speed step, 1.0 when there is none.
    pub fn ostim_default_speed(&self) -> f32 {
        let default_speed =
            self.ostim.get("defaultSpeed").and_then(Value::as_u64).unwrap_or(0) as usize;
        self.ostim
            .get("speeds")
            .and_then(Value::as_array)
            .and_then(|speeds| speeds.get(default_speed))
            .and_then(|s| s.get("playbackSpeed"))
            .and_then(Value::as_f64)
            .filter(|v| *v > 0.0)
            .unwrap_or(1.0) as f32
    }

    /// Takes the graph link data (`nav`, `links`) from `live`, replacing what is here.
    pub fn keep_ostim_links(&mut self, live: &Stage) {
        for key in ["nav", "links"] {
            match live.ostim.get(key) {
                Some(value) => self.ostim.insert(key.into(), value.clone()),
                None => self.ostim.remove(key),
            };
        }
    }
}

impl Position {
    /// A `penis` requirement on a non-male actor makes OStim equip a strap-on.
    pub(crate) fn has_ostim_strap_on(&self) -> bool {
        let required = self
            .ostim
            .get("requirements")
            .and_then(Value::as_array)
            .is_some_and(|list| list.iter().any(|r| r.as_str() == Some("penis")));
        required && !self.sex.male
    }

    /// Adds or removes the `penis` requirement. Other requirements are kept.
    pub(crate) fn set_ostim_strap_on(&mut self, on: bool) {
        let mut list = self
            .ostim
            .get("requirements")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        list.retain(|r| r.as_str() != Some("penis"));
        if on {
            list.push("penis".into());
        }
        if list.is_empty() {
            self.ostim.remove("requirements");
        } else {
            self.ostim.insert("requirements".into(), list.into());
        }
    }
}
