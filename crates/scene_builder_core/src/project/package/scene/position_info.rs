use serde::{Deserialize, Serialize};

use crate::definitions::Sex;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct PositionInfo {
    pub sex: Sex,
    pub race: String,
    pub scale: f32,
    pub submissive: bool,
    pub vampire: bool,
    pub dead: bool,
}

impl Default for PositionInfo {
    fn default() -> Self {
        PositionInfo {
            sex: Default::default(),
            race: String::from("Human"),
            scale: 1.0,
            submissive: false,
            vampire: false,
            dead: false,
        }
    }
}
