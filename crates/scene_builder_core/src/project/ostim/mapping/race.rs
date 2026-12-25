//! OStim actor `type` <-> project race key.

use crate::definitions::racekeys::get_race_keys_string;

const RENAMED: &[(&str, &str)] = &[
    ("npc", "Human"),
    ("atronachflame", "Flame Atronach"),
    ("atronachfrost", "Frost Atronach"),
    ("atronachstorm", "Storm Atronach"),
    ("boarmount", "Boar (Mounted)"),
    ("chaurusflyer", "Chaurus Hunter"),
    ("scrib", "Ash Hopper"),
    ("spidergiant", "Giant Spider"),
    ("spiderlarge", "Large Spider"),
];

/// Race keys with no known OStim actor type.
const UNTYPED: &[&str] = &[
    "Boar (Any)",
    "Chicken",
    "Cow",
    "Dog",
    "Mudcrab",
    "Netch",
    "Wisp",
    "Wispmother",
    "Wolf",
];

fn squash(race: &str) -> String {
    race.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// An absent `type` is `npc`. Unknown types return `None`.
pub fn actor_type_to_race(actor_type: Option<&str>) -> Option<String> {
    let wanted = actor_type.unwrap_or("npc").to_ascii_lowercase();
    if let Some((_, race)) = RENAMED.iter().find(|(ostim, _)| *ostim == wanted) {
        return Some((*race).to_string());
    }
    get_race_keys_string()
        .into_iter()
        .find(|race| !UNTYPED.contains(&race.as_str()) && squash(race) == wanted)
}

pub fn race_to_actor_type(race: &str) -> Option<String> {
    if UNTYPED.contains(&race) {
        return None;
    }
    if let Some((ostim, _)) = RENAMED.iter().find(|(_, key)| *key == race) {
        return Some((*ostim).to_string());
    }
    get_race_keys_string()
        .iter()
        .any(|key| key == race)
        .then(|| squash(race))
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/mapping/race.rs"]
mod tests;
