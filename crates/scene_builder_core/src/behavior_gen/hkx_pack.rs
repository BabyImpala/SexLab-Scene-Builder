//! Havok XML <-> HKX conversion (SSE/amd64 out, SE or LE in), in memory or on disk.

use havok_serde::HavokClass;
use std::{collections::HashSet, fs, io, path::Path};
use serde_hkx::bytes::serde::hkx_header::HkxHeader;
use serde_hkx::HavokSort as _;
use serde_hkx_features::ClassMap;

/// Why packing Havok XML into HKX bytes failed.
#[derive(Debug)]
pub enum HkxPackError {
    /// The XML is malformed or has a dangling pointer.
    Parse(String),
    /// The class graph has a dependency cycle, a dangling pointer, an object
    /// not reachable from `hkRootLevelContainer`, or no `hkRootLevelContainer`.
    GraphInvalid(String),
    /// Writing the HKX bytes failed.
    Serialize(String),
    /// Reading an HKX file back into XML failed.
    Unpack(String),
}

impl std::fmt::Display for HkxPackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Parse(s) => write!(f, "HKX pack failed: parse xml: {s}"),
            Self::GraphInvalid(s) => write!(f, "HKX pack failed: graph invalid: {s}"),
            Self::Serialize(s) => write!(f, "HKX pack failed: serialize: {s}"),
            Self::Unpack(s) => write!(f, "HKX unpack failed: {s}"),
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

/// Every object must be reachable from `hkRootLevelContainer`.
///
/// `serde_hkx`'s sort only moves objects it reaches from the root. Anything else
/// is kept, placed after the reachable set, and still written into the `.hkx`,
/// so a template bug that detaches a subtree would ship silently. Reject it here
/// instead.
///
/// If there is no `hkRootLevelContainer` this returns `Ok`; the checked sort
/// reports that case.
fn check_no_orphans(classes: &ClassMap<'_>) -> Result<(), HkxPackError> {
    let Some(root) = classes
        .iter()
        .find(|(_, class)| class.name() == "hkRootLevelContainer")
        .map(|(key, _)| *key)
    else {
        return Ok(());
    };

    let mut reached = HashSet::new();
    let mut stack = vec![root];
    while let Some(key) = stack.pop() {
        if !reached.insert(key) {
            continue;
        }
        if let Some(class) = classes.get(&key) {
            for dep in class.deps_indexes() {
                if dep != 0 && classes.contains_key(&dep) {
                    stack.push(dep);
                }
            }
        }
    }

    let mut orphans: Vec<usize> = classes
        .keys()
        .copied()
        .filter(|key| !reached.contains(key))
        .collect();
    if orphans.is_empty() {
        return Ok(());
    }
    orphans.sort_unstable();

    let shown: Vec<String> = orphans
        .iter()
        .take(10)
        .map(|key| format!("#{key} ({})", classes[key].name()))
        .collect();
    let more = if orphans.len() > 10 { ", ..." } else { "" };
    Err(HkxPackError::GraphInvalid(format!(
        "{} object(s) not reachable from hkRootLevelContainer: {}{more}",
        orphans.len(),
        shown.join(", ")
    )))
}

/// Pack Havok XML → SSE (amd64) HKX bytes, fully in memory.
///
/// Same steps `convert(.., Format::Amd64)` runs (parse, sort, `new_skyrim_se`),
/// except the sort is the checked variant, which rejects dependency cycles and a
/// missing `hkRootLevelContainer`. Every pointer is additionally checked to
/// resolve to a real object, and every object must be reachable from the root,
/// before anything is written.
pub fn xml_to_hkx_bytes(xml: &str) -> Result<Vec<u8>, HkxPackError> {
    let mut classes = parse_xml(xml)?;
    check_no_dangling_pointers(&classes)?;
    check_no_orphans(&classes)?;
    classes
        .checked_sort_for_bytes()
        .map_err(|e| HkxPackError::GraphInvalid(e.to_string()))?;
    serde_hkx::to_bytes(&classes, &HkxHeader::new_skyrim_se())
        .map_err(|e| HkxPackError::Serialize(e.to_string()))
}

/// Unpack HKX bytes (SE or LE) into Havok XML text.
pub fn hkx_bytes_to_xml(bytes: &[u8]) -> Result<String, HkxPackError> {
    let mut classes: ClassMap<'_> =
        serde_hkx::from_bytes(bytes).map_err(|e| HkxPackError::Unpack(e.to_string()))?;
    let top_ptr = classes
        .sort_for_xml()
        .map_err(|e| HkxPackError::Unpack(e.to_string()))?;
    serde_hkx::to_string(&classes, top_ptr).map_err(|e| HkxPackError::Unpack(e.to_string()))
}

/// Failure converting a file: reading/writing it, or the conversion itself.
#[derive(Debug)]
pub enum HkxFileError {
    Io(io::Error),
    Pack(HkxPackError),
}

impl std::fmt::Display for HkxFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Pack(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for HkxFileError {}

impl From<io::Error> for HkxFileError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<HkxPackError> for HkxFileError {
    fn from(e: HkxPackError) -> Self {
        Self::Pack(e)
    }
}

/// Write `bytes` to `out` via a sibling temp file + rename, so a failed write
/// never truncates an existing file.
pub(crate) fn write_atomic(out: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut tmp_name = out.as_os_str().to_owned();
    tmp_name.push(".slsb-tmp");
    let tmp = std::path::PathBuf::from(tmp_name);
    if let Err(e) = fs::write(&tmp, bytes).and_then(|_| fs::rename(&tmp, out)) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

/// Convert a Havok XML file to an SSE `.hkx` file.
pub fn xml_file_to_hkx(in_xml: &Path, out_hkx: &Path) -> Result<(), HkxFileError> {
    let xml = fs::read_to_string(in_xml)?;
    let bytes = xml_to_hkx_bytes(&xml)?;
    write_atomic(out_hkx, &bytes)?;
    Ok(())
}

/// Convert an `.hkx` file (SE or LE) to Havok XML.
pub fn hkx_file_to_xml(in_hkx: &Path, out_xml: &Path) -> Result<(), HkxFileError> {
    let bytes = fs::read(in_hkx)?;
    let xml = hkx_bytes_to_xml(&bytes)?;
    write_atomic(out_xml, xml.as_bytes())?;
    Ok(())
}
