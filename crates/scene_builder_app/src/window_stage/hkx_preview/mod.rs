//! Bare-bones HKX animation preview support (human skeleton only).
//!
//! Decodes a Skyrim SE animation `.hkx` and a human `skeleton.hkx` and answers "where are the joints at time t". No rendering
//! lives here.
//!
//! - [`load`] — read skeletons and clips from disk.
//! - [`decode`] — spline-compressed / interleaved animation decoding, `Clip`.
//! - [`pose`] — `Skeleton`, `Xform` and the pose math.
//! - [`sample`] — joint positions of a skeleton playing a clip at time t.
//! - [`index`] — `HkxIndex`, finds animation files by event name.

pub mod decode;
pub mod index;
pub mod load;
pub mod pose;
pub mod sample;
