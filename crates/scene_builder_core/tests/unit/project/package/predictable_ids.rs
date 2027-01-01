use super::*;
use crate::project::package::scene::Scene;
use crate::project::package::scene::position::Position;
use crate::project::package::scene::stage::Stage;

/// A linear two-actor scene with one stage per entry of `stages`.
fn scene(name: &str, stages: &[&str]) -> Scene {
    let mut scene = Scene::default();
    scene.name = name.into();
    for event in stages {
        let mut stage = Stage::new(&scene);
        stage.positions = vec![Position::new(None); 2];
        stage.set_stage_id(event);
        scene.stages.push(stage);
    }
    scene.root = scene.stages[0].id.clone();
    let ids: Vec<NanoID> = scene.stages.iter().map(|s| s.id.clone()).collect();
    for (i, id) in ids.iter().enumerate() {
        let mut node = Node::default();
        node.dest = ids.get(i + 1).cloned().into_iter().collect();
        scene.graph.insert(id.clone(), node);
    }
    scene
}

fn pack(scenes: Vec<Scene>) -> Package {
    let mut pack = Package::new();
    pack.pack_name = "MyPack".into();
    for scene in scenes {
        pack.scenes.insert(scene.id.clone(), scene);
    }
    pack.apply_predictable_ids();
    pack
}

fn stage_ids(scene: &Scene) -> Vec<NanoID> {
    scene.stages.iter().map(|s| s.id.clone()).collect()
}

#[test]
fn derived_ids_never_change() {
    // Changing these values resets the settings of every player.
    assert_eq!(NanoID::derived_prefix(&["mypack"]).0, "4gcn");
    assert_eq!(NanoID::derived_nanoid(&["scene", "mypack"]).0, "sc209kon");
}

#[test]
fn same_content_gives_same_ids() {
    let a = pack(vec![scene("Hug", &["hug_S1", "hug_S2"])]);
    let b = pack(vec![scene("Hug", &["hug_S1", "hug_S2"])]);
    assert_eq!(a.prefix_hash, b.prefix_hash);
    assert_eq!(
        a.scenes.keys().collect::<Vec<_>>(),
        b.scenes.keys().collect::<Vec<_>>()
    );
    assert_eq!(stage_ids(&a.scenes[0]), stage_ids(&b.scenes[0]));
}

#[test]
fn additions_keep_existing_ids() {
    let old = pack(vec![scene("Hug", &["hug_S1", "hug_S2"])]);
    let new = pack(vec![
        scene("Kiss", &["kiss_S1"]),
        scene("Hug", &["hug_S1", "hug_S2", "hug_S3"]),
    ]);
    let (before, after) = (&old.scenes[0], &new.scenes[1]);
    assert_eq!(before.id, after.id);
    assert_eq!(stage_ids(before), stage_ids(after)[..2]);
}

#[test]
fn repeats_get_distinct_ids() {
    let pack = pack(vec![
        scene("Hug", &["hug_S1", "hug_S1"]),
        scene("Hug", &["hug_S1", "hug_S1"]),
    ]);
    assert_eq!(pack.scenes.len(), 2);
    let ids: HashSet<NanoID> = pack.scenes.values().flat_map(stage_ids).collect();
    assert_eq!(ids.len(), 4);
}

#[test]
fn graph_follows_the_new_ids() {
    let pack = pack(vec![scene("Hug", &["hug_S1", "hug_S2"])]);
    let scene = &pack.scenes[0];
    let ids = stage_ids(scene);
    assert_eq!(scene.root, ids[0]);
    assert_eq!(scene.graph[&ids[0]].dest, vec![ids[1].clone()]);
    assert!(scene.graph[&ids[1]].dest.is_empty());
    assert_eq!(scene.graph_issue(), None);
}
