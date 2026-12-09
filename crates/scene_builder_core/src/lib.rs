//! Domain library for SexLab Scene Builder packs.
//!
//! - [`package`] — the `Package` data model: one project file, made of scenes, each
//!   made of stages and positions. Also load/save, SLAL import/export, and FNIS
//!   generation for it.
//! - [`definitions`] — shared value types and lookup tables used across the model.
//! - [`encode_binary`] — the `.slr` binary encoding trait.
//! - [`behavior_gen`] — clean-room Behavior.hkx generation.
//! - [`hkx_pack`] — Havok XML <-> HKX conversion (bytes and files).

pub mod behavior_gen;
pub mod definitions;
pub mod encode_binary;
pub mod hkx_pack;
pub mod package;
pub mod progress;

pub use progress::{NullProgress, Progress};
