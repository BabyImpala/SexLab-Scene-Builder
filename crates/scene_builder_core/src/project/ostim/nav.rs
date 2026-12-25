//! Navigation data kept in `Stage.ostim` under `nav` and `links`.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::definitions::NanoID;

/// The node file an entry was read from, so export writes it back there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DeclaredBy {
    Own,
    Origin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Button {
    pub declared_by: DeclaredBy,
    /// The navigation entry without `origin` and `destination`.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub meta: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoTransition {
    pub event: String,
    /// `None` for a node-level transition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<usize>,
}

/// Data for a graph link. A link can exist through `auto` alone.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LinkData {
    /// More than one only when the source repeats a navigation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<Button>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto: Vec<AutoTransition>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Out,
    In,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkEnd {
    /// A stage in another scene of the project.
    Stage(NanoID),
    /// An OStim id that is not in the project.
    Ostim(String),
}

/// A navigation that leaves or enters the scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExternalLink {
    pub direction: Direction,
    pub end: LinkEnd,
    #[serde(flatten)]
    pub button: Button,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StageNav {
    /// Keyed by destination stage.
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub nav: IndexMap<NanoID, LinkData>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<ExternalLink>,
}

impl StageNav {
    pub fn read(data: &Map<String, Value>) -> serde_json::Result<Self> {
        serde_json::from_value(Value::Object(data.clone()))
    }

    pub fn write(&self, data: &mut Map<String, Value>) -> serde_json::Result<()> {
        data.remove("nav");
        data.remove("links");
        if let Value::Object(fields) = serde_json::to_value(self)? {
            data.extend(fields);
        }
        Ok(())
    }
}

/// Whether a button's keys mark it as the way back: a very low priority, a return icon, or a
/// description that is "Return" or starts with "Return ".
pub fn looks_like_return(meta: &Map<String, Value>) -> bool {
    let text = |key: &str| {
        let value = meta.get(key).and_then(Value::as_str).unwrap_or_default();
        value.trim().to_ascii_lowercase()
    };
    let description = text("description");
    meta.get("priority")
        .and_then(Value::as_i64)
        .is_some_and(|p| p <= -999)
        || text("icon").contains("return")
        || description == "return"
        || description.starts_with("return ")
}

#[cfg(test)]
#[path = "../../../tests/unit/project/ostim/nav.rs"]
mod tests;
