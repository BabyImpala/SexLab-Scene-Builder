use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Sex {
    pub male: bool,
    pub female: bool,
    pub futa: bool,
}

impl Sex {
    /// Male only (the default).
    pub fn male() -> Self {
        Self {
            male: true,
            female: false,
            futa: false,
        }
    }

    /// Female only.
    pub fn female() -> Self {
        Self {
            male: false,
            female: true,
            futa: false,
        }
    }

    /// Placeholder gender for SLAL's `"type"` actor.
    pub fn all() -> Self {
        Self {
            male: true,
            female: true,
            futa: true,
        }
    }
}

impl Default for Sex {
    fn default() -> Self {
        Self {
            male: true,
            female: false,
            futa: false,
        }
    }
}
