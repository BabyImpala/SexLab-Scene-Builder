use scene_builder_core::project::package::scene::stage::Stage;

use super::*;

#[test]
fn a_looping_hub_keeps_the_root_leftmost() {
    let mut scene = Scene::default();
    for _ in 0..4 {
        let stage = Stage::new(&scene);
        scene.stages.push(stage);
    }
    let ids: Vec<NanoID> = scene.stages.iter().map(|s| s.id.clone()).collect();
    for (from, to) in [(0, 1), (0, 2), (0, 3), (1, 2), (2, 3)] {
        for (a, b) in [(from, to), (to, from)] {
            scene
                .graph
                .entry(ids[a].clone())
                .or_insert_with(|| assign_default_node_coords(a))
                .dest
                .push(ids[b].clone());
        }
    }

    scene.root = ids[0].clone();

    let layout = compute_nodes_layout_hashmap(&scene);
    let nodes = layout
        .iter()
        .map(|(id, &(x, y))| (id.clone(), Pos2::new(x, y)))
        .collect();
    let links = route_links(&nodes, &scene);

    assert!(ids[1..].iter().all(|id| layout[&ids[0]].0 < layout[id].0));
    assert_eq!(links.values().flatten().flatten().count(), 10);
}
