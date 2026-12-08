use havok_serde::HavokClass;
use serde_hkx::bytes::serde::hkx_header::HkxHeader;
use serde_hkx::HavokSort as _;
use serde_hkx_features::ClassMap;

/// Why packing Havok XML into HKX bytes failed.
#[derive(Debug)]
pub enum HkxPackError {
    /// The XML is malformed or has a dangling pointer.
    Parse(String),
    /// The class graph has a dependency cycle, a dangling pointer, or no
    /// `hkRootLevelContainer`.
    GraphInvalid(String),
    /// Writing the HKX bytes failed.
    Serialize(String),
}

impl std::fmt::Display for HkxPackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(s) => write!(f, "HKX pack failed: parse xml: {s}"),
            Self::GraphInvalid(s) => write!(f, "HKX pack failed: graph invalid: {s}"),
            Self::Serialize(s) => write!(f, "HKX pack failed: serialize: {s}"),
        }
    }
}

impl std::error::Error for HkxPackError {}

/// Parse Havok XML into a class map. Fails on malformed XML. Does NOT catch
/// dangling pointers - the XML deserializer stores each `#id` reference as a
/// plain index and never looks it up, so a reference to a nonexistent object
/// parses cleanly; see [`check_no_dangling_pointers`].
fn parse_xml(xml: &str) -> Result<ClassMap<'_>, HkxPackError> {
    serde_hkx::from_str(xml).map_err(|e| HkxPackError::Parse(e.to_string()))
}

/// Every object's non-null (`!= 0`) dependency pointers must resolve to another
/// object actually present in the map.
///
/// `HavokSort::checked_sort_for_bytes` does NOT catch this: its own cycle-detection
/// walk (`check_cycle` in `serde_hkx::sort`) treats a dependency key missing from
/// the map as a leaf and returns `Ok(())` for it, by design (it only checks for
/// cycles, not missing nodes) - so a dangling pointer silently survives sort and
/// would otherwise only surface as a corrupt/crashing `.hkx` in-game.
fn check_no_dangling_pointers(classes: &ClassMap<'_>) -> Result<(), HkxPackError> {
    for (key, class) in classes {
        for dep in class.deps_indexes() {
            if dep != 0 && !classes.contains_key(&dep) {
                return Err(HkxPackError::GraphInvalid(format!(
                    "object #{key} ({}) points at #{dep}, which does not exist",
                    class.name()
                )));
            }
        }
    }
    Ok(())
}

/// Pack Havok XML → SSE (amd64) HKX bytes, fully in memory.
///
/// Same steps `convert(.., Format::Amd64)` runs (parse, sort, `new_skyrim_se`),
/// except the sort is the checked variant, which rejects dependency cycles and a
/// missing `hkRootLevelContainer`, and every pointer is additionally checked to
/// resolve to a real object before anything is written.
pub fn xml_to_hkx_bytes(xml: &str) -> Result<Vec<u8>, HkxPackError> {
    let mut classes = parse_xml(xml)?;
    check_no_dangling_pointers(&classes)?;
    classes
        .checked_sort_for_bytes()
        .map_err(|e| HkxPackError::GraphInvalid(e.to_string()))?;
    serde_hkx::to_bytes(&classes, &HkxHeader::new_skyrim_se())
        .map_err(|e| HkxPackError::Serialize(e.to_string()))
}
