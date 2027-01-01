use std::fs;

use scene_builder_core::definitions::Sex;
use scene_builder_core::project::package::Package;
use scene_builder_core::project::package::scene::Scene;
use scene_builder_core::project::package::scene::position_info::PositionInfo;
use scene_builder_core::project::slal::export::{
    scene_to_slal_animation, slal_actor_type, slal_timer_seconds,
};

use super::{female_slot, test_pos, test_stage, two_stage_scene};

#[test]
fn male_with_futa_exports_as_male_strap_on() {
    let info = PositionInfo {
        sex: Sex {
            male: true,
            female: false,
            futa: true,
        },
        ..Default::default()
    };
    let (ty, _, strap) = slal_actor_type(&info).unwrap();
    assert_eq!(ty, "Male");
    assert!(strap);
}

#[test]
fn female_with_futa_exports_as_female() {
    let info = PositionInfo {
        sex: Sex {
            male: false,
            female: true,
            futa: true,
        },
        ..Default::default()
    };
    let (ty, _, strap) = slal_actor_type(&info).unwrap();
    assert_eq!(ty, "Female");
    assert!(!strap);
}

#[test]
fn male_and_female_without_futa_exports_as_type() {
    let info = PositionInfo {
        sex: Sex {
            male: true,
            female: true,
            futa: false,
        },
        ..Default::default()
    };
    let (ty, race, strap) = slal_actor_type(&info).unwrap();
    assert_eq!(ty, "type");
    assert!(race.is_none());
    assert!(!strap);
}

#[test]
fn futa_only_exports_as_type() {
    let info = PositionInfo {
        sex: Sex {
            male: false,
            female: false,
            futa: true,
        },
        ..Default::default()
    };
    let (ty, race, strap) = slal_actor_type(&info).unwrap();
    assert_eq!(ty, "type");
    assert!(race.is_none());
    assert!(!strap);
}

#[test]
fn all_genders_enabled_exports_as_type() {
    let info = PositionInfo {
        sex: Sex::all(),
        ..Default::default()
    };
    let (ty, race, strap) = slal_actor_type(&info).unwrap();
    assert_eq!(ty, "type");
    assert!(race.is_none());
    assert!(!strap);
}

#[test]
fn slal_export_emits_position_flags_and_sos() {
    let mut female = test_pos("TestAnim_A1_S1");
    female.slal_opts.open_mouth = true;
    female.slal_opts.silent = true;
    let mut male = test_pos("TestAnim_A2_S1");
    male.slal_opts.strap_on = true;
    male.slal_opts.schlong = 4;

    let stage = test_stage("stg1", vec![female, male], "");
    let scene = Scene {
        name: "Test Anim".into(),
        stages: vec![stage],
        positions: vec![
            PositionInfo {
                sex: Sex {
                    male: false,
                    female: true,
                    futa: false,
                },
                ..Default::default()
            },
            PositionInfo {
                sex: Sex {
                    male: true,
                    female: false,
                    futa: false,
                },
                ..Default::default()
            },
        ],
        ..Default::default()
    };

    let anim = scene_to_slal_animation(&scene).unwrap();
    let actors = anim["actors"].as_array().unwrap();
    let f0 = &actors[0]["stages"][0];
    assert_eq!(f0["open_mouth"], true);
    assert_eq!(f0["silent"], true);
    assert!(f0.get("strap_on").is_none());
    assert!(f0.get("sos").is_none());

    let m0 = &actors[1]["stages"][0];
    assert_eq!(m0["strap_on"], true);
    assert_eq!(m0["sos"], 4);
    assert!(m0.get("open_mouth").is_none());
}

#[test]
fn slal_export_male_futa_still_writes_strap_on() {
    let male = test_pos("TestAnim_A1_S1");
    let stage = test_stage("stg1", vec![male], "");
    let scene = Scene {
        name: "Futa Slot".into(),
        stages: vec![stage],
        positions: vec![PositionInfo {
            sex: Sex {
                male: true,
                female: false,
                futa: true,
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    let anim = scene_to_slal_animation(&scene).unwrap();
    assert_eq!(anim["actors"][0]["type"], "Male");
    assert_eq!(anim["actors"][0]["stages"][0]["strap_on"], true);
}

#[test]
fn slal_export_emits_anim_sound_and_stage_override() {
    let s1 = test_stage("stg1", vec![test_pos("SoundAnim_A1_S1")], "Squishing");
    let s2 = test_stage("stg2", vec![test_pos("SoundAnim_A1_S2")], "Sucking");
    let scene = Scene {
        name: "Sound Test".into(),
        stages: vec![s1, s2],
        positions: vec![PositionInfo {
            sex: Sex {
                male: false,
                female: true,
                futa: false,
            },
            ..Default::default()
        }],
        ..Default::default()
    };
    let anim = scene_to_slal_animation(&scene).unwrap();
    assert_eq!(anim["sound"], "Squishing");
    let stages = anim["stages"].as_array().unwrap();
    assert_eq!(stages.len(), 1);
    assert_eq!(stages[0]["number"], 2);
    assert_eq!(stages[0]["sound"], "Sucking");
}

#[test]
fn slal_export_uses_event_names_as_stage_ids_and_fnis_events() {
    let scene = two_stage_scene("sc1", "Big Guy", "Anubs_ABG_A1_S1", "Anubs_ABG_A1_S2");
    let anim = scene_to_slal_animation(&scene).unwrap();
    let stages = anim["actors"][0]["stages"].as_array().unwrap();
    assert_eq!(stages[0]["id"], "Anubs_ABG_A1_S1");
    assert_eq!(stages[1]["id"], "Anubs_ABG_A1_S2");
    assert_eq!(anim["id"], "Anubs_ABG");

    let tmp = std::env::temp_dir().join(format!("slsb_slal_names_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let mut pack = Package::new();
    pack.pack_name = "TestPack".into();
    pack.scenes.insert(scene.id.clone(), scene);
    pack.write_fnis_files_slal(&tmp).unwrap();
    let list = fs::read_to_string(
        tmp.join("meshes/actors/character/animations/TestPack/FNIS_TestPack_List.txt"),
    )
    .unwrap();
    assert!(list.contains("' Anubs_ABG"), "{list}");
    assert!(list.contains("s Anubs_ABG_A1_S1 ABG_A1_S1.hkx"), "{list}");
    assert!(list.contains("+ Anubs_ABG_A1_S2 ABG_A1_S2.hkx"), "{list}");
    // Native SLAL animlists carry no SLSB options (`md`, `a`, `Tn`, `o`).
    assert!(!list.contains("-md"), "{list}");
    assert!(!list.contains("b Anubs_ABG"), "{list}");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn slal_export_falls_back_to_events_when_names_missing_or_repeated() {
    let dup = two_stage_scene("a", "Dup", "Same", "same");
    let anim = scene_to_slal_animation(&dup).unwrap();
    assert_eq!(anim["actors"][0]["stages"][0]["id"], "ABG_A1_S1");
    let missing = two_stage_scene("b", "Missing", "Only_One", "");
    let anim = scene_to_slal_animation(&missing).unwrap();
    assert_eq!(anim["actors"][0]["stages"][1]["id"], "ABG_A1_S2");

    let mut pack = Package::new();
    for sc in [
        two_stage_scene("c", "C", "Shared_1", "C_2"),
        two_stage_scene("d", "D", "Shared_1", "D_2"),
        two_stage_scene("e", "E", "E_1", "E_2"),
    ] {
        pack.scenes.insert(sc.id.clone(), sc);
    }
    let ids = pack.slal_name_scene_ids();
    assert_eq!(ids.len(), 1);
    assert!(ids.contains("e"));
}

#[test]
fn slal_timer_converts_ms_to_seconds() {
    assert!((slal_timer_seconds(5000.0) - 5.0).abs() < f32::EPSILON);
    assert_eq!(slal_timer_seconds(0.0), 0.0);
}

#[test]
fn slal_export_writes_add_cum_only_when_set() {
    let mut set_pos = test_pos("CumAnim_A1_S1");
    set_pos.slal_opts.add_cum = 3;
    let stage = test_stage("stg1", vec![set_pos, test_pos("CumAnim_A2_S1")], "");
    let scene = Scene {
        name: "Cum Test".into(),
        tags: vec!["Vaginal".into(), "Creampie".into()],
        stages: vec![stage],
        positions: vec![female_slot(), female_slot()],
        ..Default::default()
    };
    let anim = scene_to_slal_animation(&scene).unwrap();
    let actors = anim["actors"].as_array().unwrap();
    assert_eq!(actors[0]["add_cum"], 3);
    assert!(
        actors[1].get("add_cum").is_none(),
        "must not be inferred from tags"
    );
}
