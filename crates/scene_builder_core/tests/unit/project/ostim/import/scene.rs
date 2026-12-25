use std::path::Path;

use super::*;

#[test]
fn names_are_the_scene_key_as_written() {
    let path = Path::new("x/OStim2PCowgirlHoldingHipMF.json");
    assert_eq!(
        readable_name("$OStim2PCowgirlHoldingHipMF", path, "idle"),
        "$OStim2PCowgirlHoldingHipMF"
    );
    assert_eq!(
        readable_name("$OStimCookingPot2PBehindMF", path, "idle"),
        "$OStimCookingPot2PBehindMF"
    );
    assert_eq!(
        readable_name("$OStimChair2PStandingSittingMF", path, "idle"),
        "$OStimChair2PStandingSittingMF"
    );
}

#[test]
fn file_name_is_the_fallback_and_folder_the_last_resort() {
    let path = Path::new("x/OStim1PSittingF.json");
    assert_eq!(readable_name("", path, "idle"), "OStim1PSittingF");
    assert_eq!(readable_name("", Path::new(""), "idle"), "idle");
}
