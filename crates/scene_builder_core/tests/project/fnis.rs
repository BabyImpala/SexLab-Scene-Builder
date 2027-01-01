use std::collections::HashMap;
use std::fs;

use scene_builder_core::definitions::Sex;
use scene_builder_core::definitions::racekeys::map_race_to_folder;
use scene_builder_core::project::fnis::{flush_fnis_lists, write_fnis_line};
use scene_builder_core::project::package::Package;
use scene_builder_core::project::package::scene::Scene;
use scene_builder_core::project::package::scene::position_info::PositionInfo;

use super::{test_pos, test_stage, two_stage_scene};

#[test]
fn enrich_from_fnis_overwrites_anim_obj_by_event() {
    let mut male = test_pos("yhd9B_Billyy_ChairDildo_A1_S1");
    male.anim_obj = String::new();
    let stage = test_stage("stg1", vec![male], "");
    let mut pack = Package::new();
    let scene = Scene {
        name: "Chair Dildo".into(),
        stages: vec![stage],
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
    pack.scenes.insert(scene.id.clone(), scene);

    let tmp = std::env::temp_dir().join(format!("slsb_fnis_enrich_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let list = tmp.join("FNIS_Test_List.txt");
    fs::write(
        &list,
        "s -o B_Billyy_ChairDildo_A1_S1 Chair.hkx AOChairA AOShockyDogDildoB\n",
    )
    .unwrap();

    let summary = pack.enrich_from_fnis_animlists(&[list]).unwrap();
    assert_eq!(summary.positions_updated, 1);
    let scene = pack.scenes.values().next().unwrap();
    assert_eq!(
        scene.stages[0].positions[0].anim_obj,
        "AOChairA,AOShockyDogDildoB"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn import_slal_pack_enriched_auto_enriches_fnis_lists() {
    let tmp = std::env::temp_dir().join(format!("slsb_slal_pack_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let json = tmp.join("pack.json");
    fs::write(
        &json,
        r#"{
  "name": "TestPack",
  "animations": [
    {
      "name": "Chair Dildo",
      "creature_race": "",
      "tags": "Furniture",
      "actors": [
        {
          "type": "female",
          "stages": [
            { "id": "yhd9B_Billyy_ChairDildo_A1_S1" }
          ]
        }
      ]
    }
  ]
}"#,
    )
    .unwrap();

    let anim_dir = tmp
        .join("meshes")
        .join("actors")
        .join("character")
        .join("animations")
        .join("TestPack");
    fs::create_dir_all(&anim_dir).unwrap();
    fs::write(
        anim_dir.join("FNIS_TestPack_List.txt"),
        "s -o B_Billyy_ChairDildo_A1_S1 Chair.hkx AOChairA AOShockyDogDildoB\n",
    )
    .unwrap();

    let pack = Package::import_slal_pack_enriched(tmp.clone(), None).unwrap();
    assert_eq!(pack.pack_name, "TestPack");
    assert_eq!(pack.scenes.len(), 1);
    let scene = pack.scenes.values().next().unwrap();
    assert_eq!(
        scene.stages[0].positions[0].anim_obj,
        "AOChairA,AOShockyDogDildoB"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn race_folders_use_forward_slashes() {
    assert_eq!(map_race_to_folder("Human").unwrap(), "character");
    assert_eq!(map_race_to_folder("Ash Hopper").unwrap(), "dlc02/scrib");
    assert_eq!(
        map_race_to_folder("Chaurus Hunter").unwrap(),
        "dlc01/chaurusflyer"
    );
    assert!(!map_race_to_folder("Boar").unwrap().contains('\\'));
}

#[test]
fn fnis_lists_use_nested_paths_and_crlf() {
    let tmp = std::env::temp_dir().join(format!("slsb_fnis_layout_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let mut events: HashMap<&str, Vec<String>> = HashMap::new();
    events.insert("Human", vec!["b -md abcdEvent Event.hkx".into()]);
    events.insert("Ash Hopper", vec!["b -md abcdHopper Hopper.hkx".into()]);
    flush_fnis_lists(&tmp, "AnPack", &events, false).unwrap();

    let human = tmp
        .join("meshes")
        .join("actors")
        .join("character")
        .join("animations")
        .join("AnPack")
        .join("FNIS_AnPack_List.txt");
    let hopper = tmp
        .join("meshes")
        .join("actors")
        .join("dlc02")
        .join("scrib")
        .join("animations")
        .join("AnPack")
        .join("FNIS_AnPack_scrib_List.txt");
    assert!(human.is_file(), "missing {}", human.display());
    assert!(hopper.is_file(), "missing {}", hopper.display());

    let human_bytes = fs::read(&human).unwrap();
    assert!(
        human_bytes.windows(2).any(|w| w == b"\r\n"),
        "AnimList must use CRLF for Pandora/FNIS on Windows"
    );
    assert_eq!(
        human_bytes.iter().filter(|&&b| b == b'\n').count(),
        human_bytes.windows(2).filter(|w| *w == b"\r\n").count(),
        "every LF must be part of CRLF"
    );

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn write_fnis_line_emits_crlf() {
    let tmp = std::env::temp_dir().join(format!("slsb_fnis_line_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let path = tmp.join("list.txt");
    {
        let file = fs::File::create(&path).unwrap();
        let mut w = std::io::BufWriter::new(file);
        write_fnis_line(&mut w, "b -md abcdE E.hkx").unwrap();
        write_fnis_line(&mut w, "").unwrap();
    }
    assert_eq!(fs::read(&path).unwrap(), b"b -md abcdE E.hkx\r\n\r\n");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn slal_footik_flag_round_trips_from_fnis_list_to_slal_export_only() {
    let mut scene = two_stage_scene("sc1", "Big Guy", "Anubs_ABG_A1_S1", "Anubs_ABG_A1_S2");
    let mut pack = Package::new();
    pack.pack_name = "TestPack".into();
    scene.stages[0].positions[0].event = vec!["Anubs_ABG_A1_S1".into()];
    scene.stages[1].positions[0].event = vec!["Anubs_ABG_A1_S2".into()];
    pack.scenes.insert(scene.id.clone(), scene);

    let tmp = std::env::temp_dir().join(format!("slsb_slal_footik_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let src = tmp.join("FNIS_Src_List.txt");
    fs::write(
        &src,
        "Version V1.0\r\n\r\n' ABG\r\ns -AVbHumanoidFootIKDisable Anubs_ABG_A1_S1 ABG_A1_S1.hkx\r\n+ Anubs_ABG_A1_S2 ABG_A1_S2.hkx\r\n",
    )
    .unwrap();
    pack.enrich_from_fnis_animlists(&[src]).unwrap();
    let scene = pack.scenes.values().next().unwrap();
    assert!(
        scene.stages[0].positions[0]
            .event_fnis_opts(0)
            .iter()
            .any(|t| t.eq_ignore_ascii_case("AVbHumanoidFootIKDisable"))
    );
    assert!(
        !scene.stages[1].positions[0]
            .event_fnis_opts(0)
            .iter()
            .any(|t| t.eq_ignore_ascii_case("AVbHumanoidFootIKDisable"))
    );

    let out = tmp.join("out");
    pack.write_fnis_files_slal(&out).unwrap();
    let list = fs::read_to_string(
        out.join("meshes/actors/character/animations/TestPack/FNIS_TestPack_List.txt"),
    )
    .unwrap();
    assert!(
        list.contains("s -AVbHumanoidFootIKDisable Anubs_ABG_A1_S1 Anubs_ABG_A1_S1.hkx"),
        "{list}"
    );
    assert!(
        list.contains("+ Anubs_ABG_A1_S2 Anubs_ABG_A1_S2.hkx"),
        "{list}"
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn fnis_options_are_kept_per_event_in_a_sequence() {
    let mut scene = two_stage_scene("sc2", "Seq", "Seq_A1_S1", "Seq_A1_S2");
    scene.stages[0].positions[0].event = vec!["Seq_A1_S1".into(), "Seq_A1_S2".into()];
    let mut pack = Package::new();
    pack.pack_name = "TestPack".into();
    pack.scenes.insert(scene.id.clone(), scene);

    let tmp = std::env::temp_dir().join(format!("slsb_per_event_opts_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let src = tmp.join("FNIS_Src_List.txt");
    fs::write(
        &src,
        "Version V1.0\r\n\r\ns Seq_A1_S1 Seq_A1_S1.hkx\r\n+ -md,AVbHumanoidFootIKDisable Seq_A1_S2 Seq_A1_S2.hkx\r\n",
    )
    .unwrap();
    pack.enrich_from_fnis_animlists(&[src]).unwrap();

    let pos = &pack.scenes.values().next().unwrap().stages[0].positions[0];
    assert_eq!(pos.slal_opts.fnis_opts.len(), 2);
    assert!(pos.event_fnis_opts(0).is_empty());
    assert_eq!(
        pos.event_fnis_opts(1).to_vec(),
        vec!["md".to_string(), "AVbHumanoidFootIKDisable".to_string()]
    );
    let _ = fs::remove_dir_all(&tmp);
}
