use super::*;

fn pack(name: &str, dirs: &[&str]) -> PathBuf {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_anim_{}_{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&pack);
    for dir in dirs {
        std::fs::create_dir_all(pack.join(dir)).unwrap();
    }
    pack
}

#[test]
fn one_folder_across_races_is_found_once() {
    let pack = pack(
        "one",
        &[
            "meshes/actors/character/animations/MFID/Sub",
            "meshes/actors/character/Animations/MFID",
            "meshes/actors/dragon/animations/mfid",
        ],
    );

    let names = animation_folders(&pack).unwrap();

    assert_eq!(names.len(), 1);
    assert!(names[0].eq_ignore_ascii_case("mfid"));
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn two_folders_are_both_listed() {
    let pack = pack(
        "two",
        &[
            "A/meshes/actors/character/animations/Alpha",
            "B/meshes/actors/character/animations/Beta",
        ],
    );

    let names = animation_folders(&pack).unwrap();

    assert_eq!(names, ["Alpha", "Beta"]);
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn animations_outside_meshes_actors_are_ignored() {
    let pack = pack(
        "other",
        &["Data/animations/Other", "meshes/animations/Other"],
    );

    assert!(animation_folders(&pack).unwrap().is_empty());
    let _ = std::fs::remove_dir_all(&pack);
}

#[test]
fn meshes_are_found_above_a_folder_without_them() {
    let pack = pack(
        "above",
        &[
            "Data/meshes/actors/character/animations/X",
            "Data/Option/SKSE",
        ],
    );

    let found = meshes_above(&pack.join("Data/Option")).unwrap();

    assert_eq!(found, pack.join("Data/meshes"));
    let _ = std::fs::remove_dir_all(&pack);
}
