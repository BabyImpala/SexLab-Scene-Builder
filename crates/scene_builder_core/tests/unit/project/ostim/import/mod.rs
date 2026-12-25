use super::*;
use crate::project::ostim::nav::{Direction, LinkEnd, StageNav};

#[test]
fn imports_graph_links_transitions_and_cross_links() {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_import_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pack);
    let folder = pack.join("SKSE/Plugins/OStim/scenes/Folder");
    std::fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, json: &str| std::fs::write(folder.join(name), json).unwrap();
    std::fs::create_dir_all(pack.join("meshes/actors/character/animations/MFID")).unwrap();
    write(
        "A.json",
        r#"{"modpack":"Pack","speeds":[{"animation":"AnimA"},{"animation":"Fast"}],
            "navigations":[{"destination":"b"},{"origin":"OStimIdle","priority":1}],
            "actors":[{"intendedSex":"female"}]}"#,
    );
    write(
        "B.json",
        r#"{"speeds":[{"animation":"AnimB"}],"destination":"A","length":1.5,
            "actors":[{"intendedSex":"female"}]}"#,
    );

    let imported = import_ostim_pack(&pack, None).unwrap();

    assert_eq!(imported.package.pack_name, "Pack");
    assert_eq!(imported.package.anim_dir_name, "MFID");
    let scene = imported.package.scenes.values().next().unwrap();
    let (a, b) = (&scene.stages[0], &scene.stages[1]);
    assert_eq!(a.positions[0].event, ["AnimA_0"]);
    assert_eq!(scene.graph[&a.id].dest, [b.id.clone()]);
    assert_eq!(scene.graph[&b.id].dest, [a.id.clone()]);
    assert_eq!(b.extra.fixed_len, 1500.0);
    assert_eq!(a.ostim["path"], "Folder/A.json");
    assert_eq!(b.ostim["path"], "Folder/B.json");
    let nav = StageNav::read(&a.ostim).unwrap();
    assert_eq!(nav.links[0].direction, Direction::In);
    assert_eq!(nav.links[0].end, LinkEnd::Ostim("OStimIdle".into()));
    let _ = std::fs::remove_dir_all(&pack);
}
