//! Reads FNIS AnimList files. Writing is in [`super::write`].

use std::collections::HashMap;

/// One AnimList line's AnimObjects, keyed later by event name (lowercase).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FnisAnimObjects {
    pub anim_objs: Vec<String>,
}

/// Parses a FNIS AnimList into event → AnimObject names. Tokens after the `.hkx` file are AnimObjects
/// (hand-edited by authors). Event names are lowercased for matching.
pub fn parse_fnis_list(text: &str) -> HashMap<String, FnisAnimObjects> {
    let mut out: HashMap<String, FnisAnimObjects> = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('\'') {
            continue;
        }
        let splits: Vec<&str> = line.split_whitespace().collect();
        if splits.is_empty() {
            continue;
        }
        let first = splits[0].to_ascii_lowercase();
        if first == "version" || first.ends_with("version") {
            continue;
        }

        let mut anim_file: Option<&str> = None;
        let mut anim_event: Option<&str> = None;
        let mut anim_objects: Vec<String> = Vec::new();

        for (i, split) in splits.iter().enumerate() {
            if split.len() <= 1 {
                continue;
            }
            if split.starts_with('-') {
                continue;
            }
            if split.to_ascii_lowercase().contains(".hkx") {
                anim_file = Some(split);
                if i > 0 {
                    anim_event = Some(splits[i - 1]);
                }
            } else if anim_event.is_some() {
                let obj = (*split).to_string();
                if !anim_objects.iter().any(|o| o.eq_ignore_ascii_case(&obj)) {
                    anim_objects.push(obj);
                }
            }
        }

        let (Some(_), Some(event)) = (anim_file, anim_event) else {
            continue;
        };
        if anim_objects.is_empty() {
            continue;
        }
        out.insert(
            event.to_ascii_lowercase(),
            FnisAnimObjects {
                anim_objs: anim_objects,
            },
        );
    }
    out
}

/// FNIS option token that disables foot IK. Kept in the option list like any other token.
pub const FOOT_IK_DISABLE_OPTION: &str = "AVbHumanoidFootIKDisable";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FnisAnimFile {
    pub event: String,
    pub stem: String,
    /// Folder of the file relative to the list, `\`-separated, empty if beside it.
    pub dir: String,
    /// Every option token on this line except `o`, which is derived from the AnimObjects.
    pub options: Vec<String>,
}

pub fn parse_fnis_anim_files(text: &str) -> Vec<FnisAnimFile> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('\'') {
            continue;
        }
        let splits: Vec<&str> = line.split_whitespace().collect();
        let Some(i) = splits.iter().position(|t| t.to_ascii_lowercase().ends_with(".hkx")) else {
            continue;
        };
        if i == 0 {
            continue;
        }
        let event = splits[i - 1];
        if event.starts_with('-') || event.len() <= 1 {
            continue;
        }
        let file = splits[i].replace('/', "\\");
        let (dir, name) = file.rsplit_once('\\').unwrap_or(("", &file));
        let stem = &name[..name.len() - ".hkx".len()];
        if stem.is_empty() {
            continue;
        }
        let options = splits[..i - 1]
            .iter()
            .filter_map(|t| t.strip_prefix('-'))
            .flat_map(|t| t.split(','))
            .filter(|o| !o.is_empty() && !o.eq_ignore_ascii_case("o"))
            .map(str::to_string)
            .collect();
        out.push(FnisAnimFile {
            event: event.to_ascii_lowercase(),
            stem: stem.to_string(),
            dir: dir.to_string(),
            options,
        });
    }
    out
}

/// `(lowercase event, file stem)` for every AnimList line, with or without AnimObjects.
pub fn parse_fnis_event_files(text: &str) -> Vec<(String, String)> {
    parse_fnis_anim_files(text)
        .into_iter()
        .map(|f| (f.event, f.stem))
        .collect()
}

/// Map from each key minus its first 4 chars to the full key, for [`lookup_fnis_objects_in`].
pub fn fnis_tail_index(map: &HashMap<String, FnisAnimObjects>) -> HashMap<&str, &str> {
    map.keys()
        .filter_map(|k| k.get(4..).map(|tail| (tail, k.as_str())))
        .collect()
}

pub fn lookup_fnis_objects_in<'a>(
    map: &'a HashMap<String, FnisAnimObjects>,
    tails: &HashMap<&'a str, &'a str>,
    event: &str,
) -> Option<(&'a str, &'a FnisAnimObjects)> {
    let key = event.to_ascii_lowercase();
    if let Some((k, v)) = map.get_key_value(&key) {
        return Some((k.as_str(), v));
    }
    // SLR events are often `{4-char-hash}{classicEvent}`
    if let Some((k, v)) = key.get(4..).and_then(|rest| map.get_key_value(rest)) {
        return Some((k.as_str(), v));
    }
    // Classic list event may include a hash the project event already has
    let k = tails.get(key.as_str())?;
    map.get_key_value(*k).map(|(k, v)| (k.as_str(), v))
}

pub fn anim_objs_to_csv(objs: &[String]) -> String {
    objs.iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(",")
}
