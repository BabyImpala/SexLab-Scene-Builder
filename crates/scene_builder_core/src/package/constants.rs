//! Format constants shared across more than one package submodule.

/// Current package serialization version.
pub const VERSION: u8 = 4;

/// SLSB stores fixed-length stage timers in milliseconds; SLAL JSON uses seconds.
pub const MS_PER_SECOND: f32 = 1000.0;

/// `.slr` registry folder under the export root.
pub const SLR_REGISTRY_DIR: &str = "SKSE/SexLab/Registry";

/// SLAL animation JSON folder under the export root.
pub const SLAL_JSON_DIR: &str = "SLAnims/json";

/// How aggressively SLAL import adds `futa` to a human position's allowed sexes.
/// Tiers are cumulative; scenes tagged `futa` are never touched.
/// - `0`: off.
/// - `1`: creature scenes whose only human actors are male (no human female).
/// - `2`: plus Human positions that carry `strap_on` in the SLAL source.
/// - `3`: plus every Human position.
pub const FLEXIBILITY_LVL_FUTA: i32 = 2;

/// Keep a decompiled copy of each generated `*_Behavior.hkx` next to it (same
/// stem, `.xml` extension), for diffing against a reference. The sidecar is
/// produced the same way the CLI's `hkx-to-xml` command would (pack, then
/// decompile the resulting bytes back to XML via `hkx_bytes_to_xml`) rather
/// than dumping the pre-pack XML template, since the two do not match
/// byte-for-byte (object order/formatting differ) and only the decompiled
/// form is comparable to a reference `.xml` pulled from a real `.hkx`.
/// The `SLSB_KEEP_BEHAVIOR_XML` env var forces this on regardless.
pub const KEEP_BEHAVIOR_XML: bool = false;
