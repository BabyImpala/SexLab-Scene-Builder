//! OStim pack animlist helpers: the list's name and the folders its lines name.

/// The animlist name a pack gets: the FNIS name, so Pandora and FNIS read it.
pub fn default_list_name(pack_folder: &str) -> String {
    format!("FNIS_{pack_folder}_List.txt")
}

/// One `b` line of an animlist, read as data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedLine {
    pub event: String,
    /// File name of the clip, without `.hkx`. It can differ from the event's name.
    pub file: String,
    /// Folder of the clip under the pack's own animations folder, `/`-separated. Empty when the
    /// line points outside the pack.
    pub folder: String,
    /// Directory as the line writes it, `\`-separated: inside the pack it has no `..`, and a
    /// line that points at another pack keeps `..\<pack>\...`.
    pub dir: String,
    /// Plays once (`a`).
    pub one_shot: bool,
}

/// The `b` lines of an animlist, in order. Comments and other line types are skipped. A path
/// without `..` is relative to the pack's folder; `..\<pack>\...` is the same folder written
/// from the list's folder, and `..\<other>\...` points at another pack.
pub fn listed_lines(body: &str, pack: &str) -> Vec<ListedLine> {
    let mut lines = Vec::new();
    for line in body.lines().filter(|l| !l.starts_with('\'')) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.first() != Some(&"b") {
            continue;
        }
        let (one_shot, rest) = match parts.get(1).and_then(|p| p.strip_prefix('-')) {
            Some(flags) => (flags.split(',').any(|f| f == "a"), &parts[2..]),
            None => (false, &parts[1..]),
        };
        let (Some(event), Some(path)) = (rest.first(), rest.get(1)) else {
            continue;
        };
        let segments: Vec<&str> = path.split(['\\', '/']).filter(|s| !s.is_empty()).collect();
        let Some((_, dirs)) = segments.split_last() else {
            continue;
        };
        let file = segments
            .last()
            .map_or("", |name| name.strip_suffix(".hkx").unwrap_or(name))
            .to_string();
        let (folder, dir) = match dirs.split_first() {
            Some((&"..", tail)) => match tail.split_first() {
                Some((own, inside)) if own.eq_ignore_ascii_case(pack) => {
                    (inside.join("/"), inside.join("\\"))
                }
                _ => (String::new(), format!("..\\{}", tail.join("\\"))),
            },
            _ => (dirs.join("/"), dirs.join("\\")),
        };
        lines.push(ListedLine {
            event: event.to_string(),
            file,
            folder,
            dir,
            one_shot,
        });
    }
    lines
}

#[cfg(test)]
#[path = "../../../tests/unit/project/ostim/animlist.rs"]
mod tests;
