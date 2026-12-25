use super::*;
use crate::project::package::scene::Scene;

fn stages() -> (Stage, NanoID) {
    let scene = Scene::default();
    (Stage::new(&scene), NanoID("target".into()))
}

#[test]
fn fields_round_trip_through_the_stage() {
    let (mut stage, to) = stages();
    let meta = LinkMeta {
        description: "Kiss".into(),
        priority: Some(2000),
        icon: "OStim/action/kissing".into(),
        border: "#FF6699zz".into(),
    };

    meta.write(&mut stage, &to).unwrap();
    let read = LinkMeta::read(&stage, &to);

    assert_eq!(read.description, "Kiss");
    assert_eq!(read.priority, Some(2000));
    assert_eq!(read.icon, "OStim/action/kissing");
    assert_eq!(
        read.border, "FF6699",
        "the # and non-hex characters are dropped"
    );
}

#[test]
fn other_keys_on_the_button_are_kept() {
    let (mut stage, to) = stages();
    let mut nav = StageNav::default();
    let mut meta = Map::new();
    meta.insert("noWarnings".into(), true.into());
    meta.insert("description".into(), "Old".into());
    nav.nav.entry(to.clone()).or_default().buttons.push(Button {
        declared_by: DeclaredBy::Origin,
        meta,
    });
    nav.write(&mut stage.ostim).unwrap();

    LinkMeta {
        description: "New".into(),
        ..LinkMeta::default()
    }
    .write(&mut stage, &to)
    .unwrap();

    let nav = StageNav::read(&stage.ostim).unwrap();
    let button = &nav.nav[&to].buttons[0];
    assert_eq!(
        button.declared_by,
        DeclaredBy::Origin,
        "where it is declared does not change"
    );
    assert_eq!(button.meta["description"], "New");
    assert_eq!(button.meta["noWarnings"], true);
}

#[test]
fn clearing_every_field_removes_the_button_and_the_link() {
    let (mut stage, to) = stages();
    LinkMeta {
        description: "Kiss".into(),
        ..LinkMeta::default()
    }
    .write(&mut stage, &to)
    .unwrap();
    assert!(StageNav::read(&stage.ostim).unwrap().nav.contains_key(&to));

    LinkMeta::default().write(&mut stage, &to).unwrap();

    assert!(StageNav::read(&stage.ostim).unwrap().nav.is_empty());
    assert!(stage.ostim.get("nav").is_none());
}

#[test]
fn a_link_that_has_only_auto_transitions_keeps_them() {
    let (mut stage, to) = stages();
    let mut nav = StageNav::default();
    nav.nav
        .entry(to.clone())
        .or_default()
        .auto
        .push(super::super::nav::AutoTransition {
            event: "Go".into(),
            actor: None,
        });
    nav.write(&mut stage.ostim).unwrap();

    LinkMeta {
        description: "Label".into(),
        ..LinkMeta::default()
    }
    .write(&mut stage, &to)
    .unwrap();
    LinkMeta::default().write(&mut stage, &to).unwrap();

    let nav = StageNav::read(&stage.ostim).unwrap();
    assert_eq!(nav.nav[&to].auto.len(), 1);
    assert!(nav.nav[&to].buttons.is_empty());
}

#[test]
fn links_to_other_scenes_are_added_once_edited_and_removed() {
    let (mut stage, to) = stages();
    let meta = LinkMeta {
        description: "Over there".into(),
        ..LinkMeta::default()
    };

    add_link(&mut stage, &to, &meta).unwrap();
    add_link(&mut stage, &to, &meta).unwrap();
    let links = outgoing_links(&stage);
    assert_eq!(links.len(), 1);
    assert_eq!(LinkMeta::of_link(&links[0].1).description, "Over there");

    let changed = LinkMeta {
        priority: Some(500),
        ..meta
    };
    write_link(&mut stage, links[0].0, &changed).unwrap();
    assert_eq!(
        LinkMeta::of_link(&outgoing_links(&stage)[0].1).priority,
        Some(500)
    );

    remove_link(&mut stage, links[0].0).unwrap();
    assert!(outgoing_links(&stage).is_empty());
}

#[test]
fn a_copied_stage_drops_its_identity_and_links_but_keeps_its_data() {
    let (mut stage, to) = stages();
    stage.ostim.insert("id".into(), "Original".into());
    stage.ostim.insert("path".into(), "Folder/Original.json".into());
    stage.ostim.insert("noRandomSelection".into(), true.into());
    LinkMeta {
        description: "Kiss".into(),
        ..LinkMeta::default()
    }
    .write(&mut stage, &to)
    .unwrap();

    detach_copy(&mut stage);

    for key in ["id", "path", "nav", "links"] {
        assert!(stage.ostim.get(key).is_none(), "{key} must not be copied");
    }
    assert_eq!(stage.ostim["noRandomSelection"], true);
}

#[test]
fn a_rerouted_link_keeps_its_label() {
    let (mut stage, old) = stages();
    let new = NanoID("inserted".into());
    LinkMeta {
        description: "Kiss".into(),
        ..LinkMeta::default()
    }
    .write(&mut stage, &old)
    .unwrap();

    copy_link_data(&mut stage, &old, &new).unwrap();

    assert_eq!(LinkMeta::read(&stage, &new).description, "Kiss");
    assert_eq!(LinkMeta::read(&stage, &old).description, "Kiss");
}
