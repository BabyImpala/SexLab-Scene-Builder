use serde::{Deserialize, Serialize};

use super::Offset;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct FurnitureData {
    pub furni_types: Vec<String>,
    pub allow_bed: bool,
    pub offset: Offset,
}

impl Default for FurnitureData {
    fn default() -> Self {
        Self {
            furni_types: vec!["None".into()],
            allow_bed: Default::default(),
            offset: Default::default(),
        }
    }
}
