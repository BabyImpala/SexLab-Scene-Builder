//! OStim furniture type <-> `FurnitureData::furni_types`.

/// Types with no project equivalent map to `None`; the caller keeps the original string.
pub fn ostim_to_furni_types(furniture: &str) -> Vec<String> {
    let types: &[&str] = match furniture.to_ascii_lowercase().as_str() {
        "bed" => &["BedRoll", "BedSingle", "BedDouble"],
        "bedroll" => &["BedRoll"],
        "singlebed" => &["BedSingle"],
        "doublebed" => &["BedDouble"],
        "wall" | "shelf" => &["Wall"],
        "table" => &["Table"],
        "tableleanmarker" | "tableleanmarkerbbls" => &["TableCounter"],
        "bench" => &["Bench"],
        "chair" => &["Chair", "ChairCommon", "ChairMisc"],
        "cookingpot" => &["CraftCookingPot"],
        "alchemytable" => &["CraftAlchemy"],
        "enchantingtable" => &["CraftEnchanting"],
        _ => &["None"],
    };
    types.iter().map(|t| (*t).to_string()).collect()
}

/// Best single OStim type for scenes that have no stored OStim furniture string.
pub fn furni_types_to_ostim(furni_types: &[String]) -> Option<&'static str> {
    let has = |wanted: &str| furni_types.iter().any(|t| t == wanted);
    let beds = ["BedRoll", "BedSingle", "BedDouble"];
    if beds.iter().filter(|bed| has(bed)).count() > 1 {
        return Some("bed");
    }
    [
        ("BedRoll", "bedroll"),
        ("BedSingle", "singlebed"),
        ("BedDouble", "doublebed"),
        ("Wall", "wall"),
        ("TableCounter", "tableleanmarker"),
        ("Table", "table"),
        ("Bench", "bench"),
        ("BenchNoble", "bench"),
        ("BenchMisc", "bench"),
        ("Chair", "chair"),
        ("ChairCommon", "chair"),
        ("ChairWood", "chair"),
        ("ChairBar", "chair"),
        ("ChairNoble", "chair"),
        ("ChairMisc", "chair"),
        ("Throne", "chair"),
        ("ThroneRiften", "chair"),
        ("ThroneNordic", "chair"),
        ("CraftCookingPot", "cookingpot"),
        ("CraftAlchemy", "alchemytable"),
        ("CraftEnchanting", "enchantingtable"),
    ]
    .into_iter()
    .find(|(furni, _)| has(furni))
    .map(|(_, ostim)| ostim)
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/mapping/furniture.rs"]
mod tests;
