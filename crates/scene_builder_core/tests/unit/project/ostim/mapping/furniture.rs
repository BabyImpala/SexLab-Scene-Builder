use super::*;

#[test]
fn ostim_types_round_trip() {
    for ostim in [
        "bed",
        "bedroll",
        "singlebed",
        "doublebed",
        "wall",
        "table",
        "tableleanmarker",
        "bench",
        "chair",
        "cookingpot",
        "alchemytable",
        "enchantingtable",
    ] {
        assert_eq!(
            furni_types_to_ostim(&ostim_to_furni_types(ostim)),
            Some(ostim)
        );
    }
}

#[test]
fn shelf_maps_to_wall() {
    assert_eq!(ostim_to_furni_types("shelf"), ["Wall"]);
}

#[test]
fn unmapped_types_become_none() {
    assert_eq!(ostim_to_furni_types("unknownthing"), ["None"]);
    assert_eq!(furni_types_to_ostim(&["None".to_string()]), None);
}
