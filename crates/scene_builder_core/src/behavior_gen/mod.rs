//! Clean-room FNIS Behavior.hkx generation for AnimLists.

mod animlist;
pub mod hkx_pack;
mod generate;
mod paths;
mod race_events;
mod xml_graph;

use std::io;

use animlist::AnimlistParseError;
use hkx_pack::HkxPackError;

pub use generate::{
    generate_behavior_for_list, generate_behavior_to, generate_behaviors_under,
};
pub use paths::{behavior_path_for_list, pack_name_from_list};

#[derive(Debug)]
pub enum BehaviorGenError {
    Io(io::Error),
    Parse(AnimlistParseError),
    Pack(HkxPackError),
    /// Expected skip (unsupported AnimList types, canine alias lists already filtered by path).
    Skipped(String),
    /// AnimList is not under `meshes/actors/.../animations/<pack>/`.
    InvalidLayout(String),
    EmptyList,
    /// One or more hard failures while walking a tree.
    Failed(String),
}

impl std::fmt::Display for BehaviorGenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Parse(e) => write!(f, "{e}"),
            Self::Pack(e) => write!(f, "{e}"),
            Self::Skipped(s) | Self::InvalidLayout(s) | Self::Failed(s) => write!(f, "{s}"),
            Self::EmptyList => write!(f, "AnimList has no animation lines"),
        }
    }
}

impl From<io::Error> for BehaviorGenError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<AnimlistParseError> for BehaviorGenError {
    fn from(e: AnimlistParseError) -> Self {
        Self::Parse(e)
    }
}

impl From<HkxPackError> for BehaviorGenError {
    fn from(e: HkxPackError) -> Self {
        Self::Pack(e)
    }
}
