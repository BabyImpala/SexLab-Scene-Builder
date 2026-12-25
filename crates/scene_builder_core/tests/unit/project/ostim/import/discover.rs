use super::*;

#[test]
fn finds_each_option_root_and_only_lowercase_json() {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_find_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pack);
    for option in ["A", "B"] {
        let folder = pack.join(option).join("SKSE/Plugins/OStim/scenes/Folder");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("node.json"), "{}").unwrap();
        std::fs::write(folder.join("skipped.JSON"), "{}").unwrap();
    }

    let roots = scene_roots(&pack).unwrap();

    assert_eq!(roots.len(), 2);
    assert_eq!(roots[0].option, Path::new("A"));
    assert_eq!(roots[1].files.len(), 1);
    assert!(roots[0].dir.ends_with("A/SKSE/Plugins/OStim/scenes"));
    let _ = std::fs::remove_dir_all(&pack);
}

fn make_pack(pack: &Path, rel: &str, with_animations: bool) {
    let folder = pack.join(rel);
    std::fs::create_dir_all(folder.join("SKSE/Plugins/OStim/scenes/Folder")).unwrap();
    std::fs::write(
        folder.join("SKSE/Plugins/OStim/scenes/Folder/node.json"),
        "{}",
    )
    .unwrap();
    if with_animations {
        std::fs::create_dir_all(folder.join("meshes/actors/character/animations/Anim")).unwrap();
    }
}

#[test]
fn add_ons_are_scenes_only_siblings_listed_as_their_own_packs() {
    let root = std::env::temp_dir().join(format!("slsb_ostim_addon_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    make_pack(&root, "Main A", true);
    make_pack(&root, "Main A - Opt", false);
    make_pack(&root, "Main B", true);
    make_pack(&root, "Main B - Opt", true);

    assert!(is_add_on(&root.join("Main A - Opt")).unwrap());
    assert!(!is_add_on(&root.join("Main A")).unwrap());
    assert!(!is_add_on(&root.join("Main B - Opt")).unwrap());
    assert_eq!(
        pack_dirs(&root).unwrap(),
        [
            root.join("Main A"),
            root.join("Main A - Opt"),
            root.join("Main B"),
            root.join("Main B - Opt"),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}
