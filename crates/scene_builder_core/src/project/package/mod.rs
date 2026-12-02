//! Package module — project load/save, SLAL import/export, FNIS generation.
//!
//! Split from monolithic `package.rs` (2135 lines) into focused submodules:
//!
//! - [`types`] — `ExportKind`, `EnrichSummary`, version constant
//! - [`crud`] — `Package` struct definition, core CRUD operations
//! - [`import_slal`] — SLAL pack/JSON import parsing
//! - [`export`] — SLSB build orchestration, path resolution
//! - [`export_slal`] — SLAL JSON export, animation conversion
//! - [`fnis`] — FNIS AnimList file generation
//! - [`enrich`] — Animation enrichment from FNIS/SLAnim sources
//! - [`write_slr`] — `.slr` binary serialization (`EncodeBinary`)
//! - [`import_offsets`] — YAML offset import
//! - [`slal_io`] — SLAL file discovery helpers

pub mod crud;
pub mod enrich;
pub mod export;
pub mod export_slal;
pub mod fnis;
pub mod import_offsets;
pub mod import_slal;
pub mod slal_io;
pub mod types;
pub mod write_slr;

pub use crud::Package;
pub use export::dir_nonempty;
pub use types::{EnrichSummary, ExportKind, VERSION};
