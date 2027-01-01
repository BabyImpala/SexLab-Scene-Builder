mod export;
mod fnis;
mod slal_export;
mod slal_import;
mod slr;
mod slsb;

use scene_builder_core::definitions::{NanoID, Sex};
use scene_builder_core::project::package::scene::Scene;
use scene_builder_core::project::package::scene::position::Position;
use scene_builder_core::project::package::scene::position_info::PositionInfo;
use scene_builder_core::project::package::scene::stage::{Extra as StageExtra, Stage};

fn test_stage(id: &str, positions: Vec<Position>, sound: &str) -> Stage {
    Stage {
        id: NanoID(id.into()),
        name: String::new(),
        positions,
        tags: vec![],
        extra: StageExtra {
            fixed_len: 0.0,
            nav_text: String::new(),
            sound: sound.into(),
        },
    }
}

fn test_pos(event: &str) -> Position {
    let mut p = Position::new(None);
    p.event = vec![event.into()];
    p
}

fn named_pos(event: &str, name: &str) -> Position {
    let mut p = test_pos(event);
    p.slal_opts.event_name = name.into();
    p
}

fn female_slot() -> PositionInfo {
    PositionInfo {
        sex: Sex {
            male: false,
            female: true,
            futa: false,
        },
        ..Default::default()
    }
}

fn two_stage_scene(id: &str, name: &str, n1: &str, n2: &str) -> Scene {
    let s1 = test_stage("s1", vec![named_pos("ABG_A1_S1", n1)], "");
    let s2 = test_stage("s2", vec![named_pos("ABG_A1_S2", n2)], "");
    Scene {
        id: NanoID(id.into()),
        name: name.into(),
        stages: vec![s1, s2],
        positions: vec![female_slot()],
        ..Default::default()
    }
}
