use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Stripping {
    pub default: bool,

    pub everything: bool,
    pub nothing: bool,
    pub helmet: bool,
    pub gloves: bool,
    pub boots: bool,
}

impl Default for Stripping {
    fn default() -> Self {
        Self {
            default: true,
            everything: false,
            nothing: false,
            helmet: false,
            gloves: false,
            boots: false,
        }
    }
}
