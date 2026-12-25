use std::fs;

use super::*;
use crate::behavior_gen::hkx::index::HkxIndex;
use crate::project::ostim::import::import_ostim_pack;

fn pack_with_scene(tag: &str) -> std::path::PathBuf {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_anim_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&pack);
    let folder = pack.join("SKSE/Plugins/OStim/scenes/Folder");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(pack.join("meshes/actors/character/animations/MFID")).unwrap();
    fs::write(
        folder.join("A.json"),
        r#"{"speeds":[{"animation":"AnimA"}],
            "actors":[{"type":"npc","intendedSex":"female"},{"type":"npc","intendedSex":"male"}]}"#,
    )
    .unwrap();
    pack
}

#[test]
fn clips_are_copied_per_actor_and_listed_in_the_animlist() {
    let pack = pack_with_scene("copy");
    let out = std::env::temp_dir().join(format!("slsb_ostim_anim_copy_out_{}", std::process::id()));
    let hkx = std::env::temp_dir().join(format!("slsb_ostim_anim_hkx_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&hkx);
    fs::create_dir_all(&hkx).unwrap();
    let index = HkxIndex::new();
    for name in ["AnimA_0.hkx", "AnimA_1.hkx"] {
        fs::write(hkx.join(name), "x").unwrap();
        index.add_file(&hkx.join(name));
    }

    let imported = import_ostim_pack(&pack, None).unwrap();
    let opts = ExportOptions {
        include_hkx: Some(index),
        ..ExportOptions::default()
    };
    let report = imported.package.write_ostim_pack(&out, &opts).unwrap();

    let name = imported.package.fnis_mod_name();
    let dir = out.join("meshes/actors/character/animations").join(&name);
    assert!(dir.join("Folder/AnimA_0.hkx").exists());
    assert!(dir.join("Folder/AnimA_1.hkx").exists());
    assert_eq!(report.hkx_copied, 2);
    let list = fs::read_to_string(dir.join(format!("FNIS_{name}_List.txt"))).unwrap();
    assert!(list.contains("b -Tn AnimA_0 "));
    assert!(list.contains("b -Tn AnimA_1 "));
    for dir in [&pack, &out, &hkx] {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn an_add_on_pack_writes_no_animations() {
    let pack = pack_with_scene("addon");
    let out =
        std::env::temp_dir().join(format!("slsb_ostim_anim_addon_out_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);

    let mut imported = import_ostim_pack(&pack, None).unwrap();
    imported.package.ostim.insert("add_on".into(), true.into());
    imported
        .package
        .write_ostim_pack(&out, &ExportOptions::default())
        .unwrap();

    assert!(out.join("SKSE/Plugins/OStim/scenes/Folder/A.json").exists());
    assert!(
        !out.join("meshes").exists(),
        "an add-on must not write animations"
    );
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn an_existing_animlist_is_reused_and_its_folders_are_kept() {
    let pack = pack_with_scene("reuse");
    let out =
        std::env::temp_dir().join(format!("slsb_ostim_anim_reuse_out_{}", std::process::id()));
    let hkx =
        std::env::temp_dir().join(format!("slsb_ostim_anim_reuse_hkx_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&hkx);
    fs::create_dir_all(&hkx).unwrap();
    let index = HkxIndex::new();
    for name in ["AnimA_0.hkx", "AnimA_1.hkx"] {
        fs::write(hkx.join(name), "x").unwrap();
        index.add_file(&hkx.join(name));
    }
    // The pack already has an animlist with its own name, listing one event in another folder.
    let imported = import_ostim_pack(&pack, None).unwrap();
    let name = imported.package.fnis_mod_name();
    let dir = out.join("meshes/actors/character/animations").join(&name);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("ATT_Original_animlist.txt"),
        format!("b -Tn AnimA_0 ..\\{name}\\Grouped\\AnimA_0.hkx\n"),
    )
    .unwrap();

    let opts = ExportOptions {
        include_hkx: Some(index),
        ..ExportOptions::default()
    };
    imported.package.write_ostim_pack(&out, &opts).unwrap();

    assert!(
        dir.join("Grouped/AnimA_0.hkx").exists(),
        "listed event keeps its folder"
    );
    assert!(
        dir.join("Folder/AnimA_1.hkx").exists(),
        "new event uses the scene folder"
    );
    assert!(
        !dir.join("ATT_Original_animlist.txt").exists(),
        "the old ATT list is retired once the FNIS list holds its lines"
    );
    let list = fs::read_to_string(dir.join(format!("FNIS_{name}_List.txt"))).unwrap();
    assert_eq!(
        list.matches("AnimA_0").count(),
        2,
        "the listed event is not added again"
    );
    assert!(list.contains("b -Tn AnimA_1 "));
    for dir in [&pack, &out, &hkx] {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn sexlab_named_clips_are_found_for_a_stage_built_from_sexlab_events() {
    use crate::project::package::scene::position::Position;
    use crate::project::package::scene::stage::Stage;

    let pack = pack_with_scene("sexlab");
    let out = std::env::temp_dir().join(format!("slsb_ostim_anim_sl_out_{}", std::process::id()));
    let hkx = std::env::temp_dir().join(format!("slsb_ostim_anim_sl_hkx_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let _ = fs::remove_dir_all(&hkx);
    fs::create_dir_all(&hkx).unwrap();
    let index = HkxIndex::new();
    for name in ["Built_A1_S1.hkx", "Built_A2_S1.hkx"] {
        fs::write(hkx.join(name), "x").unwrap();
        index.add_file(&hkx.join(name));
    }

    let mut imported = import_ostim_pack(&pack, None).unwrap();
    let scene = imported.package.scenes.values_mut().next().unwrap();
    let mut first = Position::new(None);
    first.event = vec!["Built_A1_S1".into()];
    let mut second = Position::new(None);
    second.event = vec!["Built_A2_S1".into()];
    let mut stage = Stage::new(scene);
    stage.positions = vec![first, second];
    scene.stages.push(stage);

    let opts = ExportOptions {
        include_hkx: Some(index),
        ..ExportOptions::default()
    };
    imported.package.write_ostim_pack(&out, &opts).unwrap();

    let name = imported.package.fnis_mod_name();
    let dir = out
        .join("meshes/actors/character/animations")
        .join(&name)
        .join("Folder");
    assert!(
        dir.join("Built_0.hkx").exists(),
        "SexLab clip written under its OStim name"
    );
    assert!(dir.join("Built_1.hkx").exists());
    for dir in [&pack, &out, &hkx] {
        let _ = fs::remove_dir_all(dir);
    }
}
