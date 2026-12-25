use std::fs;
use std::path::Path;

use serde_json::Value;

use super::*;
use crate::definitions::InterType;
use crate::project::io::export::ExportOptions;
use crate::project::ostim::import::import_ostim_pack;
use crate::project::package::scene::Scene;

fn read(path: &Path) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn exported_nodes_keep_their_navigations_and_destinations() {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_export_in_{}", std::process::id()));
    let out = std::env::temp_dir().join(format!("slsb_ostim_export_out_{}", std::process::id()));
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
    let folder = pack.join("SKSE/Plugins/OStim/scenes/Folder");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(pack.join("meshes/actors/character/animations/MFID")).unwrap();
    fs::write(
        folder.join("A.json"),
        r#"{"modpack":"Pack","speeds":[{"animation":"AnimA"}],
            "navigations":[{"destination":"b"},{"origin":"OStimIdle","priority":1}],
            "actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();
    fs::write(
        folder.join("C.json"),
        r#"{"speeds":[{"animation":"AnimC"}],"actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();
    fs::write(
        folder.join("B.json"),
        r#"{"speeds":[{"animation":"AnimB"}],"destination":"A","length":1.5,
            "actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();

    let imported = import_ostim_pack(&pack, None).unwrap();
    imported
        .package
        .write_ostim_pack(&out, &ExportOptions::default())
        .unwrap();

    let written = out.join("SKSE/Plugins/OStim/scenes/Folder");
    let a = read(&written.join("A.json"));
    let b = read(&written.join("B.json"));

    let navs = a["navigations"].as_array().unwrap();
    assert_eq!(navs.len(), 2);
    assert!(navs[0]["destination"].as_str().unwrap().eq_ignore_ascii_case("b"));
    assert_eq!(navs[1]["origin"], "OStimIdle");
    assert_eq!(navs[1]["priority"], 1);
    assert_eq!(a["actors"].as_array().unwrap().len(), 1);
    assert!(
        a.get("name").is_none(),
        "name added to a node that had none"
    );
    assert_eq!(b["destination"], "A");
    for node in [&a, &b] {
        for key in ["id", "path", "external", "nav", "links"] {
            assert!(node.get(key).is_none(), "{key} leaked into the node file");
        }
    }
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
}

fn stage_id(scene: &Scene, id: &str) -> NanoID {
    scene
        .stages
        .iter()
        .find(|s| s.ostim.get("id").and_then(Value::as_str) == Some(id))
        .unwrap()
        .id
        .clone()
}

#[test]
fn links_edited_in_the_graph_are_exported() {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_graph_in_{}", std::process::id()));
    let out = std::env::temp_dir().join(format!("slsb_ostim_graph_out_{}", std::process::id()));
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
    let folder = pack.join("SKSE/Plugins/OStim/scenes/Folder");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(pack.join("meshes/actors/character/animations/MFID")).unwrap();
    fs::write(
        folder.join("A.json"),
        r#"{"speeds":[{"animation":"AnimA"}],
            "navigations":[{"destination":"b"},{"origin":"OStimIdle","priority":1}],
            "autoTransitions":{"climax":"c"},
            "actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();
    fs::write(
        folder.join("B.json"),
        r#"{"speeds":[{"animation":"AnimB"}],"destination":"A",
            "actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();
    fs::write(
        folder.join("C.json"),
        r#"{"speeds":[{"animation":"AnimC"}],"actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();

    let mut imported = import_ostim_pack(&pack, None).unwrap();
    let scene = imported.package.scenes.values_mut().next().unwrap();
    let (a, b, c) = (
        stage_id(scene, "A"),
        stage_id(scene, "B"),
        stage_id(scene, "C"),
    );
    // Remove A -> B in the graph, and draw C -> A.
    scene.graph.get_mut(&a).unwrap().dest.retain(|t| *t != b);
    scene.graph.get_mut(&c).unwrap().dest.push(a.clone());

    imported
        .package
        .write_ostim_pack(&out, &ExportOptions::default())
        .unwrap();

    let written = out.join("SKSE/Plugins/OStim/scenes/Folder");
    let a_json = read(&written.join("A.json"));
    let c_json = read(&written.join("C.json"));
    let a_navs = a_json["navigations"].as_array().unwrap();
    assert_eq!(a_navs.len(), 1, "removed link A -> B must not be written");
    assert_eq!(a_navs[0]["origin"], "OStimIdle");
    let c_navs = c_json["navigations"].as_array().unwrap();
    assert!(c_navs[0]["destination"].as_str().unwrap().eq_ignore_ascii_case("a"));
    assert!(c_navs[0].get("priority").is_none(), "no invented priority");
    assert!(c_navs[0].get("description").is_none(), "no invented label");
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn removed_stages_are_deleted_on_the_next_export() {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_stale_in_{}", std::process::id()));
    let out = std::env::temp_dir().join(format!("slsb_ostim_stale_out_{}", std::process::id()));
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
    let folder = pack.join("SKSE/Plugins/OStim/scenes/Folder");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(pack.join("meshes/actors/character/animations/MFID")).unwrap();
    fs::write(
        folder.join("A.json"),
        r#"{"speeds":[{"animation":"AnimA"}],"actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();
    fs::write(
        folder.join("C.json"),
        r#"{"speeds":[{"animation":"AnimC"}],"actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();

    let mut imported = import_ostim_pack(&pack, None).unwrap();
    imported
        .package
        .write_ostim_pack(&out, &ExportOptions::default())
        .unwrap();
    let c_file = out.join("SKSE/Plugins/OStim/scenes/Folder/C.json");
    assert!(c_file.exists());

    // Remove C from the project, then export again into the same folder.
    for scene in imported.package.scenes.values_mut() {
        scene
            .stages
            .retain(|s| s.ostim.get("id").and_then(Value::as_str) != Some("C"));
    }
    imported
        .package
        .write_ostim_pack(&out, &ExportOptions::default())
        .unwrap();

    assert!(
        !c_file.exists(),
        "C.json of a removed stage was left behind"
    );
    assert!(out.join("SKSE/Plugins/OStim/scenes/Folder/A.json").exists());
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn a_stage_built_in_the_app_is_written_with_its_data() {
    use crate::project::package::scene::position::Position;
    use crate::project::package::scene::stage::Stage;

    let pack = std::env::temp_dir().join(format!("slsb_ostim_new_in_{}", std::process::id()));
    let out = std::env::temp_dir().join(format!("slsb_ostim_new_out_{}", std::process::id()));
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
    let folder = pack.join("SKSE/Plugins/OStim/scenes/Folder");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(pack.join("meshes/actors/character/animations/MFID")).unwrap();
    fs::write(
        folder.join("A.json"),
        r#"{"speeds":[{"animation":"AnimA"}],"actors":[{"intendedSex":"female"}]}"#,
    )
    .unwrap();

    let mut imported = import_ostim_pack(&pack, None).unwrap();
    let scene = imported.package.scenes.values_mut().next().unwrap();
    let mut giver = Position::new(None);
    giver.event = vec!["AnimNew_0".into()];
    let mut receiver = Position::new(None);
    receiver.event = vec!["AnimNew_1".into()];
    let mut stage = Stage::new(scene);
    stage.name = "Built stage".into();
    stage.extra.fixed_len = 2000.0;
    stage.tags = vec!["climaxing".into()];
    stage.positions = vec![giver, receiver];
    scene.stages.push(stage);

    imported
        .package
        .write_ostim_pack(&out, &ExportOptions::default())
        .unwrap();

    let written = out.join("SKSE/Plugins/OStim/scenes/Folder");
    let built: Vec<Value> = fs::read_dir(&written)
        .unwrap()
        .map(|e| read(&e.unwrap().path()))
        .filter(|v| v.get("name") == Some(&Value::from("Built stage")))
        .collect();
    assert_eq!(built.len(), 1, "the new stage must be written once");
    let node = &built[0];
    assert_eq!(node["speeds"][0]["animation"], "AnimNew");
    assert_eq!(node["speeds"][0]["playbackSpeed"], 1.0);
    assert_eq!(node["length"], 2.0);
    assert!(
        node.get("modpack").is_some(),
        "built nodes carry the modpack name"
    );
    assert!(node.get("actions").is_none());
    assert_eq!(node["tags"][0], "climaxing");
    assert_eq!(
        node["noRandomSelection"], true,
        "a timed stage is not picked at random"
    );
    assert_eq!(node["actors"].as_array().unwrap().len(), 2);
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
}

fn oral_pack(tag: &str, action: &str) -> std::path::PathBuf {
    let pack = std::env::temp_dir().join(format!("slsb_ostim_oral_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&pack);
    let folder = pack.join("SKSE/Plugins/OStim/scenes/Folder");
    fs::create_dir_all(&folder).unwrap();
    fs::create_dir_all(pack.join("meshes/actors/character/animations/MFID")).unwrap();
    fs::write(
        folder.join("A.json"),
        format!(
            r#"{{"speeds":[{{"animation":"AnimA"}}],
                "actors":[{{"type":"npc","intendedSex":"female"}},{{"type":"npc","intendedSex":"female"}}],
                "actions":[{{"type":"{action}","actor":0,"target":1}},{{"type":"stroking","actor":0}}]}}"#
        ),
    )
    .unwrap();
    pack
}

fn export_a(package: &crate::project::package::Package, tag: &str) -> Value {
    let out =
        std::env::temp_dir().join(format!("slsb_ostim_oral_out_{tag}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    package.write_ostim_pack(&out, &ExportOptions::default()).unwrap();
    let node = read(&out.join("SKSE/Plugins/OStim/scenes/Folder/A.json"));
    let _ = fs::remove_dir_all(&out);
    node
}

#[test]
fn actions_tag_positions_and_are_written_as_stored() {
    let pack = oral_pack("exact", "lickingvagina");
    let mut imported = import_ostim_pack(&pack, None).unwrap();
    for scene in imported.package.scenes.values_mut() {
        for stage in &mut scene.stages {
            assert!(stage.positions[0].has_inter_tag(InterType::aOral));
            assert!(stage.positions[1].has_inter_tag(InterType::pOral));
        }
    }

    let node = export_a(&imported.package, "exact");

    let types: Vec<&str> = node["actions"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|a| a["type"].as_str())
        .collect();
    assert_eq!(types, ["lickingvagina", "stroking"]);
    // Position tags come from the actions and are not written as actor tags.
    let actors = node["actors"].as_array().unwrap();
    assert!(actors.iter().all(|a| a.get("tags").is_none()));
    let _ = fs::remove_dir_all(&pack);
}

#[test]
fn incomplete_nodes_are_reported() {
    let node = serde_json::json!({"speeds": [], "actors": [], "tags": ["transition"]});

    let problems = node_problems(node.as_object().unwrap());

    for expected in ["no name", "no speeds", "no actors", "without a destination"] {
        assert!(
            problems.iter().any(|p| p.contains(expected)),
            "missing: {expected}"
        );
    }
    let complete = serde_json::json!({
        "name": "A", "length": 2.0, "speeds": [{"animation": "X"}], "actors": [{}]
    });
    assert!(node_problems(complete.as_object().unwrap()).is_empty());
}

#[test]
fn json_only_export_writes_the_chosen_scenes_and_nothing_else() {
    let pack = oral_pack("json", "blowjob");
    let out = std::env::temp_dir().join(format!("slsb_ostim_json_out_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    let imported = import_ostim_pack(&pack, None).unwrap();
    let ids: Vec<NanoID> = imported.package.scenes.values().map(|s| s.id.clone()).collect();

    assert_eq!(
        imported.package.write_ostim_json(&out, &[], &[]).unwrap(),
        0
    );
    assert_eq!(
        imported.package.write_ostim_json(&out, &ids, &[]).unwrap(),
        1
    );

    assert!(out.join("SKSE/Plugins/OStim/scenes/Folder/A.json").exists());
    assert!(!out.join("meshes").exists());
    let _ = fs::remove_dir_all(&pack);
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn entry_nodes_lead_into_the_first_stage() {
    let pack = oral_pack("entry", "blowjob");
    let mut imported = import_ostim_pack(&pack, None).unwrap();
    for scene in imported.package.scenes.values_mut() {
        scene
            .ostim
            .insert("entry_nodes".into(), vec!["OStim3PStandingMFF"].into());
    }

    let node = export_a(&imported.package, "entry");

    assert_eq!(node["navigations"][0]["origin"], "OStim3PStandingMFF");
    let _ = fs::remove_dir_all(&pack);
}
