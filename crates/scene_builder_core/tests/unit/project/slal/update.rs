use super::*;
use crate::definitions::Node;
use crate::project::package::scene::position::Position;
use crate::project::package::scene::stage::Extra as StageExtra;

fn id(s: &str) -> NanoID {
    NanoID(s.into())
}

/// A stage whose first position plays `event`, known in SLAL as `slal_id`.
fn stage(stage_id: &str, event: &str, slal_id: &str) -> Stage {
    let mut position = Position::new(None);
    position.event = vec![event.into()];
    position.slal_opts.event_name = slal_id.into();
    Stage {
        id: id(stage_id),
        name: String::new(),
        positions: vec![position],
        tags: vec![],
        extra: StageExtra::default(),
    }
}

/// A linear scene; `stages` are (stage id, event, SLAL id).
fn scene(scene_id: &str, name: &str, stages: &[(&str, &str, &str)]) -> Scene {
    let stages: Vec<Stage> = stages.iter().map(|(s, e, n)| stage(s, e, n)).collect();
    let mut graph = HashMap::new();
    for (i, s) in stages.iter().enumerate() {
        let dest = stages
            .get(i + 1)
            .map(|next| vec![next.id.clone()])
            .unwrap_or_default();
        graph.insert(
            s.id.clone(),
            Node {
                dest,
                ..Default::default()
            },
        );
    }
    Scene {
        id: id(scene_id),
        name: name.into(),
        root: stages.first().map(|s| s.id.clone()).unwrap_or_default(),
        stages,
        graph,
        ..Default::default()
    }
}

fn package(hash: &str, author: &str, scenes: Vec<Scene>) -> Package {
    let mut p = Package::new();
    p.prefix_hash = id(hash);
    p.pack_author = author.into();
    p.scenes = scenes.into_iter().map(|s| (s.id.clone(), s)).collect();
    p
}

/// An earlier conversion that used the SLAL id as the event, as slsb-convert.py did.
fn previous() -> Package {
    package(
        "old1",
        "Author",
        vec![
            scene(
                "oldscene",
                "Doggy",
                &[
                    ("olds0001", "Pk_Doggy_A1_S1", ""),
                    ("olds0002", "Pk_Doggy_A1_S2", ""),
                ],
            ),
            scene("oldothr1", "Other", &[("oldo0001", "Pk_Other_A1_S1", "")]),
        ],
    )
}

#[test]
fn keeps_hash_and_scene_and_stage_ids_by_slal_id() {
    let mut new = package(
        "new1",
        "",
        vec![scene(
            "newscene",
            "Doggy",
            &[
                ("news0001", "doggy_A1_S1", "Pk_Doggy_A1_S1"),
                ("news0002", "doggy_A1_S2", "PK_DOGGY_A1_S2"),
            ],
        )],
    );
    let kept = new.keep_ids_from(&previous());

    assert_eq!(
        kept,
        KeptIds {
            scenes: 1,
            stages: 2
        }
    );
    assert_eq!(new.prefix_hash, id("old1"));
    assert_eq!(new.pack_author, "Author");
    let scene = &new.scenes[&id("oldscene")];
    assert_eq!(scene.id, id("oldscene"));
    let stage_ids: Vec<&NanoID> = scene.stages.iter().map(|s| &s.id).collect();
    assert_eq!(stage_ids, [&id("olds0001"), &id("olds0002")]);
    assert_eq!(scene.root, id("olds0001"));
    assert_eq!(scene.graph[&id("olds0001")].dest, [id("olds0002")]);
    assert!(scene.graph[&id("olds0002")].dest.is_empty());
    assert_eq!(scene.graph.len(), 2);
    assert_eq!(scene.graph_issue(), None);
}

#[test]
fn matches_an_earlier_conversion_by_event_too() {
    // A conversion without the SLAL id (it was not kept in the project before 3.1.2).
    let previous = package(
        "old1",
        "",
        vec![scene(
            "oldscene",
            "Doggy",
            &[("olds0001", "doggy_A1_S1", "")],
        )],
    );
    let mut new = package(
        "new1",
        "",
        vec![scene(
            "newscene",
            "Doggy",
            &[("news0001", "doggy_A1_S1", "Pk_Doggy_A1_S1")],
        )],
    );

    assert_eq!(
        new.keep_ids_from(&previous),
        KeptIds {
            scenes: 1,
            stages: 1
        }
    );
    assert_eq!(new.scenes[&id("oldscene")].stages[0].id, id("olds0001"));
}

#[test]
fn renamed_or_other_scenes_get_no_ids() {
    let mut new = package(
        "new1",
        "Mine",
        vec![
            scene(
                "newren01",
                "Doggy Renamed",
                &[("newr0001", "doggy_A1_S1", "Pk_Doggy_A1_S1")],
            ),
            scene(
                "newmov01",
                "Other",
                &[("newm0001", "moved_A1_S1", "Pk_Moved_A1_S1")],
            ),
        ],
    );
    let kept = new.keep_ids_from(&previous());

    assert_eq!(kept, KeptIds::default());
    assert_eq!(new.prefix_hash, id("old1"));
    assert_eq!(new.pack_author, "Mine");
    let ids: Vec<&NanoID> = new.scenes.keys().collect();
    assert_eq!(ids, [&id("newren01"), &id("newmov01")]);
    assert_eq!(new.scenes[&id("newren01")].stages[0].id, id("newr0001"));
}

#[test]
fn stage_ids_need_the_same_stages() {
    // A stage was added, so the stages no longer line up: the scene keeps its id only.
    let mut new = package(
        "new1",
        "",
        vec![scene(
            "newscene",
            "Doggy",
            &[
                ("news0001", "doggy_A1_S1", "Pk_Doggy_A1_S1"),
                ("news0002", "doggy_A1_S2", "Pk_Doggy_A1_S2"),
                ("news0003", "doggy_A1_S3", "Pk_Doggy_A1_S3"),
            ],
        )],
    );
    let kept = new.keep_ids_from(&previous());

    assert_eq!(
        kept,
        KeptIds {
            scenes: 1,
            stages: 0
        }
    );
    let scene = &new.scenes[&id("oldscene")];
    assert_eq!(scene.stages[0].id, id("news0001"));
    assert_eq!(scene.root, id("news0001"));
}

#[test]
fn an_earlier_id_goes_to_one_scene_only() {
    let twin = |scene_id, first_stage, second_stage| {
        scene(
            scene_id,
            "Doggy",
            &[
                (first_stage, "doggy_A1_S1", "Pk_Doggy_A1_S1"),
                (second_stage, "doggy_A1_S2", "Pk_Doggy_A1_S2"),
            ],
        )
    };
    let mut new = package(
        "new1",
        "",
        vec![
            twin("newtwin1", "twin0001", "twin0002"),
            twin("newtwin2", "twin0003", "twin0004"),
        ],
    );
    let kept = new.keep_ids_from(&previous());

    assert_eq!(kept.scenes, 1);
    assert_eq!(new.scenes.len(), 2);
    assert!(new.scenes.contains_key(&id("oldscene")));
    assert!(new.scenes.contains_key(&id("newtwin2")));
}
