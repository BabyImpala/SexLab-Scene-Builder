use std::fs;

use crate::project::ostim::import::checks::MIN_SLR_STAGES;
use crate::project::ostim::import::import_ostim_pack;

#[test]
fn a_scene_with_no_clips_of_its_own_is_ostim_only() {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_checks_{}", std::process::id()));
    let _ = fs::remove_dir_all(&pack);
    let scenes = pack.join("SKSE/Plugins/OStim/scenes");
    fs::create_dir_all(scenes.join("Menu")).unwrap();
    fs::create_dir_all(scenes.join("Act")).unwrap();
    let anims = pack.join("meshes/actors/character/animations/MFID");
    fs::create_dir_all(&anims).unwrap();
    fs::write(anims.join("Real_0.hkx"), "x").unwrap();
    fs::write(
        scenes.join("Menu/M.json"),
        r#"{"speeds":[{"animation":"Vanilla"}],"defaultSpeed":4,"actors":[{"type":"npc"}]}"#,
    )
    .unwrap();
    // A loop long enough to go into the .slr.
    for i in 0..MIN_SLR_STAGES {
        let next = (i + 1) % MIN_SLR_STAGES;
        fs::write(
            scenes.join(format!("Act/R{i}.json")),
            format!(
                r#"{{"speeds":[{{"animation":"Real"}}],"actors":[{{"type":"npc"}}],
                    "navigations":[{{"destination":"R{next}"}}]}}"#
            ),
        )
        .unwrap();
    }

    let imported = import_ostim_pack(&pack, None).unwrap();

    let only: Vec<bool> = imported.package.scenes.values().map(|s| s.is_ostim_only()).collect();
    assert_eq!(only.iter().filter(|o| **o).count(), 1);
    assert!(imported.warnings.iter().any(|w| w.contains("defaultSpeed 4")));
    let _ = fs::remove_dir_all(&pack);
}
