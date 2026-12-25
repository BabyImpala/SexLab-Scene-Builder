use super::*;

fn scene(name: &str, stages: &[&str]) -> Scene {
    let mut scene = Scene {
        name: name.into(),
        ..Default::default()
    };
    for stage_name in stages {
        let mut stage = Stage::new(&scene);
        stage.name = (*stage_name).into();
        scene.stages.push(stage);
    }
    scene
}

fn package(scenes: Vec<Scene>) -> Package {
    let mut package = Package::new();
    package.anim_dir_name = "Pack".into();
    for scene in scenes {
        package.save_scene(scene);
    }
    package
}

fn id_of(package: &Package, scene: usize, stage: usize) -> String {
    let ids = node_ids(package);
    ids[&package.scenes[scene].stages[stage].id].clone()
}

#[test]
fn new_ids_carry_pack_scene_and_stage_names() {
    let package = package(vec![scene("Cuddle", &["Stage 1"])]);

    assert_eq!(id_of(&package, 0, 0), "Pack_Cuddle_Stage_1");
}

#[test]
fn new_ids_are_unique_ignoring_case() {
    let package = package(vec![
        scene("Cuddle", &["Stage 1"]),
        scene("cuddle", &["Stage 1"]),
    ]);

    assert_eq!(id_of(&package, 0, 0), "Pack_Cuddle_Stage_1");
    assert_eq!(id_of(&package, 1, 0), "Pack_cuddle_Stage_1_2");
}

#[test]
fn stored_ids_are_kept_and_reserved_from_new_ones() {
    let mut taken = scene("Cuddle", &["Stage 1"]);
    taken.stages[0]
        .ostim
        .insert("id".into(), "pack_cuddle_stage_1".into());
    let package = package(vec![taken, scene("Cuddle", &["Stage 1"])]);

    assert_eq!(id_of(&package, 0, 0), "pack_cuddle_stage_1");
    assert_eq!(id_of(&package, 1, 0), "Pack_Cuddle_Stage_1_2");
}

#[test]
fn imported_folder_is_kept() {
    let mut scene = scene("Cuddle (2)", &[]);
    scene.ostim.insert("folder".into(), "Cuddle".into());

    assert_eq!(scene_folder(&scene), "Cuddle");
}

#[test]
fn new_folders_keep_the_ostim_prefix() {
    assert_eq!(scene_folder(&scene("Cuddle", &[])), "Cuddle");
    assert_eq!(scene_folder(&scene("OStim Rooms", &[])), "OStim_Rooms");
}

#[test]
fn scenes_live_under_skse_plugins() {
    let root = scenes_root(Path::new("out"));

    assert!(root.ends_with("SKSE/Plugins/OStim/scenes"));
}
