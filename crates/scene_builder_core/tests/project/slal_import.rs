use std::fs;
use std::path::PathBuf;

use scene_builder_core::project::fnis::strip_actor_stage_suffix;
use scene_builder_core::project::package::Package;
use scene_builder_core::project::package::scene::Scene;
use scene_builder_core::project::slal::export::scene_to_slal_animation;
use scene_builder_core::project::slal::import::SlalImportOptions;

/// Imports a three-stage animation with the given SLAL `stages` list; returns each stage's
/// `fixed_len`.
fn slal_stage_timers(dir: &str, stages: &str) -> Vec<f32> {
    let tmp = std::env::temp_dir().join(format!("{dir}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let json = tmp.join("pack.json");
    fs::write(
        &json,
        format!(
            r#"{{"name":"P","animations":[{{"name":"X","stages":{stages},"actors":[
                {{"type":"Female","stages":[{{"id":"X_A1_S1"}},{{"id":"X_A1_S2"}},{{"id":"X_A1_S3"}}]}}]}}]}}"#
        ),
    )
    .unwrap();
    let pack = import_json_plain(json);
    let _ = fs::remove_dir_all(&tmp);
    let scene = pack.scenes.values().next().unwrap();
    scene.stages.iter().map(|s| s.extra.fixed_len).collect()
}

/// Imports a standalone SLAL JSON through the app's import path, with the optional
/// tag and SLATE passes turned off.
fn import_json_plain(json: PathBuf) -> Package {
    let options = SlalImportOptions {
        extra_slate_dirs: Vec::new(),
        enforce_official_tags: false,
        apply_slate: false,
        improve_action_tags: false,
        predictable_ids: false,
    };
    Package::import_slal_pack_with(json, None, &options).unwrap()
}

use super::{test_pos, test_stage};

#[test]
fn strips_actor_stage_event_suffix() {
    assert_eq!(
        strip_actor_stage_suffix("B_B_CGGrind_A1_S1").as_deref(),
        Some("B_B_CGGrind")
    );
    assert_eq!(
        strip_actor_stage_suffix("B_B_CGGrind_A2_S5").as_deref(),
        Some("B_B_CGGrind")
    );
    assert_eq!(strip_actor_stage_suffix("NoSuffix"), None);
}

#[test]
fn slal_import_parses_literal_type_as_all_genders_enabled() {
    let tmp = std::env::temp_dir().join(format!("slsb_typegender_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let json = tmp.join("pack.json");
    fs::write(
        &json,
        r#"{"name":"P","animations":[{"name":"X","actors":[
                {"type":"type","stages":[{"id":"Anubs_ABG_A1_S1"}]}]}]}"#,
    )
    .unwrap();
    let pack = import_json_plain(json);
    let scene = pack.scenes.values().next().unwrap();
    let pos = &scene.stages[0].positions[0];
    assert!(pos.sex.male && pos.sex.female && pos.sex.futa);
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn slal_import_times_only_the_numbered_stage() {
    assert_eq!(
        slal_stage_timers("slsb_timer_1based", r#"[{"number":2,"timer":5.0}]"#),
        vec![0.0, 5000.0, 0.0]
    );
}

#[test]
fn slal_import_reads_zero_based_stage_numbers() {
    assert_eq!(
        slal_stage_timers(
            "slsb_timer_0based",
            r#"[{"number":0,"timer":3.0},{"number":1,"timer":4.0}]"#
        ),
        vec![3000.0, 4000.0, 0.0]
    );
}

#[test]
fn slal_import_sets_event_name_from_stage_id() {
    let tmp = std::env::temp_dir().join(format!("slsb_event_name_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let json = tmp.join("pack.json");
    fs::write(
        &json,
        r#"{"name":"P","animations":[{"name":"X","actors":[
                {"type":"Female","stages":[{"id":"Anubs_ABG_A1_S1"},{"id":"Anubs_ABG_A1_S2"}]},
                {"type":"Male","stages":[{"id":"Anubs_ABG_A2_S1"},{"id":"Anubs_ABG_A2_S2"}]}]}]}"#,
    )
    .unwrap();
    let pack = import_json_plain(json);
    let scene = pack.scenes.values().next().unwrap();
    let names: Vec<_> = scene
        .stages
        .iter()
        .flat_map(|s| s.positions.iter().map(|p| p.slal_opts.event_name.clone()))
        .collect();
    assert_eq!(
        names,
        [
            "Anubs_ABG_A1_S1",
            "Anubs_ABG_A2_S1",
            "Anubs_ABG_A1_S2",
            "Anubs_ABG_A2_S2"
        ]
    );
    for stage in &scene.stages {
        for pos in &stage.positions {
            assert_eq!(pos.event, vec![pos.slal_opts.event_name.clone()]);
        }
    }
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn resolve_events_rewrites_prefixed_ids_to_real_hkx_names() {
    let tmp = std::env::temp_dir().join(format!("slsb_resolve_hkx_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let anims = tmp.join("Meshes/actors/character/animations/Anubs Bigguy");
    fs::create_dir_all(&anims).unwrap();
    fs::write(anims.join("ABG_A1_S1.hkx"), b"").unwrap();
    fs::write(anims.join("ABG_A1_S2.hkx"), b"").unwrap();
    fs::write(anims.join("Solo_A1_S1.hkx"), b"").unwrap();
    let list = anims.join("FNIS_Anubs Bigguy_List.txt");
    fs::write(
        &list,
        "s -a,Tn Anubs_ABG_A1_S1 ABG_A1_S1.hkx \r\n+ Anubs_ABG_A1_S2 ABG_A1_S2.hkx \r\n",
    )
    .unwrap();

    let mut p1 = test_pos("Anubs_ABG_A1_S1");
    p1.slal_opts.event_name = "Anubs_ABG_A1_S1".into();
    let mut s1 = test_stage("s1", vec![p1], "");
    s1.name = "Anubs_ABG_S1".into();
    let s2 = test_stage("s2", vec![test_pos("Anubs_ABG_A1_S2")], "");
    let s3 = test_stage("s3", vec![test_pos("Anubs_Solo_A1_S1")], "");
    let s4 = test_stage("s4", vec![test_pos("Anubs_Missing_A1_S1")], "");
    let mut pack = Package::new();
    let scene = Scene {
        name: "t".into(),
        stages: vec![s1, s2, s3, s4],
        ..Default::default()
    };
    pack.scenes.insert(scene.id.clone(), scene);

    let n = pack.resolve_events_to_hkx_files(&[list], &tmp);
    assert_eq!(n, 3);
    let scene = pack.scenes.values().next().unwrap();
    let ev = |i: usize| scene.stages[i].positions[0].event[0].clone();
    assert_eq!(ev(0), "ABG_A1_S1");
    assert_eq!(
        scene.stages[0].positions[0].slal_opts.event_name,
        "Anubs_ABG_A1_S1"
    );
    assert_eq!(ev(1), "ABG_A1_S2");
    assert_eq!(ev(2), "Solo_A1_S1");
    assert_eq!(ev(3), "Anubs_Missing_A1_S1");
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn slal_import_and_export_convert_legacy_offsets_and_invisfurn_anchors() {
    let tmp = std::env::temp_dir().join(format!("slsb_slal_offsets_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    let json = tmp.join("pack.json");
    fs::write(
        &json,
        r#"{
  "name": "Anubs Invisible Furniture",
  "animations": [
    {
      "name": "Anubs Adult Table (Invisible)",
      "tags": "Anubs,Vaginal,MF,InvisFurn,Table",
      "actors": [
        {"type": "Female", "stages": [{"id": "Anubs_a_table_A1_S1", "forward": 56}]},
        {"type": "Male", "stages": [{"id": "Anubs_a_table_A2_S1", "forward": 56}]}
      ]
    },
    {
      "name": "Regular Floor",
      "tags": "Vaginal,MF",
      "actors": [
        {"type": "Female", "stages": [{"id": "Floor_A1_S1"}]},
        {"type": "Male", "stages": [{"id": "Floor_A2_S1", "forward": 40}]}
      ]
    },
    {
      "name": "Solo Anim",
      "tags": "Solo",
      "actors": [
        {"type": "Female", "stages": [{"id": "Solo_A1_S1", "forward": 15}]}
      ]
    }
  ]
}"#,
    )
    .unwrap();

    let pack = import_json_plain(json);
    let find = |name: &str| pack.scenes.values().find(|s| s.name == name).unwrap();

    // Multi-actor InvisFurn Table: CalcCenterAdjuster halves 56 -> 28,
    // and markerTable.nif rim delta (-22.9) + Table furniture type land on scene.furniture.
    let table = find("Anubs Adult Table (Invisible)");
    assert_eq!(table.stages[0].positions[0].offset.y, 28.0);
    assert_eq!(table.stages[0].positions[1].offset.y, 28.0);
    assert_eq!(table.furniture.offset.y, -22.9);
    assert_eq!(table.furniture.offset.r, 0.0);
    assert_eq!(table.furniture.furni_types, vec!["Table"]);

    // Export round-trip: ignores furniture.offset (marker restores it in Legacy)
    // and inverts CalcCenterAdjuster so forward returns to 56 on both actors.
    let exported_table = scene_to_slal_animation(table).unwrap();
    assert_eq!(exported_table["actors"][0]["stages"][0]["forward"], 56.0);
    assert_eq!(exported_table["actors"][1]["stages"][0]["forward"], 56.0);

    // Asymmetric 2P scene: (0, 40) -> (-20, +20), and exports back to (omitted/0, 40).
    let floor = find("Regular Floor");
    assert_eq!(floor.stages[0].positions[0].offset.y, -20.0);
    assert_eq!(floor.stages[0].positions[1].offset.y, 20.0);
    assert_eq!(floor.furniture.offset.y, 0.0);

    let exported_floor = scene_to_slal_animation(floor).unwrap();
    assert!(exported_floor["actors"][0]["stages"][0].get("forward").is_none());
    assert_eq!(exported_floor["actors"][1]["stages"][0]["forward"], 40.0);

    // Solo scene: untouched on import and export.
    let solo = find("Solo Anim");
    assert_eq!(solo.stages[0].positions[0].offset.y, 15.0);
    let exported_solo = scene_to_slal_animation(solo).unwrap();
    assert_eq!(exported_solo["actors"][0]["stages"][0]["forward"], 15.0);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn import_slal_specific_json_from_multi_pack_mod_resolves_root_and_enriches() {
    use scene_builder_core::project::slal::discovery::resolve_pack_root;

    let tmp = std::env::temp_dir().join(format!("slsb_multi_slal_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let json_dir = tmp.join("SLAnims").join("json");
    let source_dir = tmp.join("SLAnims").join("source");
    let human_anim_dir = tmp
        .join("meshes")
        .join("actors")
        .join("character")
        .join("animations")
        .join("Anub");
    let creature_anim_dir = tmp
        .join("meshes")
        .join("actors")
        .join("canine")
        .join("animations")
        .join("AnubC");
    fs::create_dir_all(&json_dir).unwrap();
    fs::create_dir_all(&source_dir).unwrap();
    fs::create_dir_all(&human_anim_dir).unwrap();
    fs::create_dir_all(&creature_anim_dir).unwrap();

    let human_json = json_dir.join("Anub_Human.json");
    fs::write(
        &human_json,
        r#"{
  "name": "Anub's Human",
  "animations": [
    {
      "name": "Human Scene",
      "tags": "Vaginal,MF",
      "actors": [
        { "type": "Female", "stages": [{ "id": "Anub_HScene_A1_S1" }] }
      ]
    }
  ]
}"#,
    )
    .unwrap();

    let creature_json = json_dir.join("Anub_Creature.json");
    fs::write(
        &creature_json,
        r#"{
  "name": "Anub's Creature",
  "animations": [
    {
      "name": "Wolf Scene",
      "creature_race": "Canines",
      "tags": "Creature,Canine",
      "actors": [
        { "type": "Female", "stages": [{ "id": "AnubC_Wolf_A1_S1" }] },
        { "type": "CreatureMale", "race": "Canines", "stages": [{ "id": "AnubC_Wolf_A2_S1" }] }
      ]
    }
  ]
}"#,
    )
    .unwrap();

    // Author source file only for the human pack.
    fs::write(source_dir.join("Anub_Human.txt"), "anim_dir(\"Anub\")\n").unwrap();

    // Include a non-UTF-8 byte in a comment to verify lossy FNIS list reading.
    let mut human_fnis = b"' Anub\x92s comment\r\n".to_vec();
    human_fnis.extend_from_slice(
        b"s -o,AVbHumanoidFootIKDisable Anub_HScene_A1_S1 HScene_A1_S1.hkx AOBed\r\n",
    );
    fs::write(human_anim_dir.join("FNIS_Anub_List.txt"), human_fnis).unwrap();

    fs::write(
        creature_anim_dir.join("FNIS_AnubC_canine_List.txt"),
        "s AnubC_Wolf_A2_S1 Wolf_A2_S1.hkx\r\n",
    )
    .unwrap();

    assert_eq!(resolve_pack_root(&human_json), Some(tmp.clone()));
    assert_eq!(resolve_pack_root(&creature_json), Some(tmp.clone()));

    // Importing Anub_Human.json imports only the human pack, resolves AnimDirName from source,
    // enriches AnimObjects & FootIK, and resolves event -> HKX stem.
    let human_pack = Package::import_slal_pack_enriched(human_json, None).unwrap();
    assert_eq!(human_pack.pack_name, "Anub's Human");
    assert_eq!(human_pack.anim_dir_name, "Anub");
    assert_eq!(human_pack.scenes.len(), 1);
    let h_scene = human_pack.scenes.values().next().unwrap();
    assert_eq!(h_scene.name, "Human Scene");
    assert_eq!(h_scene.stages[0].positions[0].anim_obj, "AOBed");
    assert!(
        h_scene.stages[0].positions[0]
            .event_fnis_opts(0)
            .iter()
            .any(|t| t.eq_ignore_ascii_case("AVbHumanoidFootIKDisable"))
    );
    assert_eq!(h_scene.stages[0].positions[0].event, vec!["HScene_A1_S1"]);

    // Importing Anub_Creature.json (no source file, and character/animations only has "Anub")
    // still resolves AnimDirName to "AnubC" via its matched canine FNIS list.
    let creature_pack = Package::import_slal_pack_enriched(creature_json, None).unwrap();
    assert_eq!(creature_pack.pack_name, "Anub's Creature");
    assert_eq!(creature_pack.anim_dir_name, "AnubC");
    assert_eq!(creature_pack.scenes.len(), 1);
    let c_scene = creature_pack.scenes.values().next().unwrap();
    assert_eq!(c_scene.name, "Wolf Scene");
    assert_eq!(c_scene.stages[0].positions[1].event, vec!["Wolf_A2_S1"]);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn import_slal_standalone_json_has_no_mod_root_and_imports_cleanly() {
    use scene_builder_core::project::slal::discovery::resolve_pack_root;

    let tmp = std::env::temp_dir().join(format!("slsb_standalone_slal_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let json = tmp.join("LoosePack.json");
    fs::write(
        &json,
        r#"{
  "name": "LoosePack",
  "animations": [
    {
      "name": "Solo",
      "tags": "Solo",
      "actors": [
        { "type": "Female", "stages": [{ "id": "Loose_Solo_A1_S1" }] }
      ]
    }
  ]
}"#,
    )
    .unwrap();

    assert_eq!(resolve_pack_root(&json), None);
    let pack = Package::import_slal_pack_enriched(json, None).unwrap();
    assert_eq!(pack.pack_name, "LoosePack");
    assert_eq!(pack.scenes.len(), 1);

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn slal_import_drops_trailing_stages_without_hkx() {
    let tmp = std::env::temp_dir().join(format!("slsb_slal_missing_stage_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fs::write(
        tmp.join("pack.json"),
        r#"{
  "name": "TestPack",
  "animations": [
    {
      "id": "Dummy", "name": "Dummy", "creature_race": "", "tags": "Vaginal",
      "actors": [
        { "type": "female", "stages": [
          { "id": "Dummy_A1_S1" }, { "id": "Dummy_A1_S2" },
          { "id": "Dummy_A1_S3" }, { "id": "Dummy_A1_S4" }
        ] }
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
        "s Dummy_A1_S1 Dummy_A1_S1.hkx\n+ Dummy_A1_S2 Dummy_A1_S2.hkx\n",
    )
    .unwrap();

    let pack = Package::import_slal_pack_enriched(tmp.clone(), None).unwrap();
    let scene = pack.scenes.values().next().unwrap();
    assert_eq!(scene.stages.len(), 2, "missing stages not dropped");
    assert_eq!(scene.graph.len(), 2);
    let last = scene.stages.last().unwrap();
    assert!(scene.graph[&last.id].dest.is_empty());
    assert!(last.positions[0].climax);
    let _ = fs::remove_dir_all(&tmp);
}
