use std::path::{Path, PathBuf};

use super::*;

fn node(path: &str, json: &str) -> ParsedNode {
    ParsedNode {
        id: Path::new(path).file_stem().unwrap().to_string_lossy().into_owned(),
        option: PathBuf::new(),
        path: path.into(),
        rel: path.into(),
        json: serde_json::from_str(json).unwrap(),
    }
}

fn sizes(nodes: Vec<ParsedNode>) -> Vec<usize> {
    group_nodes(nodes).iter().map(Vec::len).collect()
}

fn ids(groups: &[Vec<ParsedNode>]) -> Vec<Vec<&str>> {
    groups
        .iter()
        .map(|g| g.iter().map(|n| n.id.as_str()).collect())
        .collect()
}

#[test]
fn a_folder_alone_does_not_make_a_scene() {
    let nodes = vec![
        node("a/x.json", r#"{"actors":[{}]}"#),
        node("a/y.json", r#"{"actors":[{}]}"#),
    ];

    assert_eq!(sizes(nodes), [1, 1]);
}

#[test]
fn navigation_ties_nodes_with_the_same_cast() {
    let nodes = vec![
        node(
            "a/x.json",
            r#"{"navigations":[{"destination":"y"},{"destination":"z"}],"actors":[{}]}"#,
        ),
        node(
            "a/y.json",
            r#"{"navigations":[{"destination":"x"}],"actors":[{}]}"#,
        ),
        node(
            "a/z.json",
            r#"{"navigations":[{"destination":"x"}],"actors":[{},{}]}"#,
        ),
    ];

    assert_eq!(sizes(nodes), [2, 1]);
}

#[test]
fn links_across_folders_join_only_into_an_entered_node() {
    let nodes = vec![
        node(
            "a/x.json",
            r#"{"navigations":[{"destination":"y"}],"actors":[{}]}"#,
        ),
        node("b/y.json", r#"{"actors":[{}]}"#),
    ];

    assert_eq!(sizes(nodes), [1, 1]);
}

#[test]
fn links_across_folders_with_different_casts_do_not_join() {
    let nodes = vec![
        node(
            "a/x.json",
            r#"{"navigations":[{"destination":"y"}],"actors":[{}]}"#,
        ),
        node("b/y.json", r#"{"actors":[{},{}]}"#),
    ];

    assert_eq!(sizes(nodes), [1, 1]);
}

#[test]
fn transitions_are_grouped_like_any_node() {
    let nodes = vec![
        node(
            "a.json",
            r#"{"destination":"b","origin":"c","actors":[{}]}"#,
        ),
        node("b.json", r#"{"actors":[{}]}"#),
        node(
            "c.json",
            r#"{"navigations":[{"destination":"a"}],"actors":[{}]}"#,
        ),
    ];

    assert_eq!(ids(&group_nodes(nodes)), [vec!["b", "a"], vec!["c"]]);
}

#[test]
fn auto_transitions_tie_nodes_that_are_entered() {
    let nodes = vec![
        node(
            "a/z.json",
            r#"{"navigations":[{"destination":"x"}],"actors":[{}]}"#,
        ),
        node(
            "a/x.json",
            r#"{"autoTransitions":{"Climax":"y"},"actors":[{}]}"#,
        ),
        node("a/y.json", r#"{"actors":[{}]}"#),
    ];

    assert_eq!(sizes(nodes), [2, 1]);
}

#[test]
fn missing_destinations_are_ignored() {
    let nodes = vec![node(
        "a/x.json",
        r#"{"navigations":[{"destination":"nope"}],"actors":[{}]}"#,
    )];

    assert_eq!(sizes(nodes), [1]);
}

#[test]
fn larger_groups_come_first_and_members_are_sorted_by_id() {
    let nodes = vec![
        node("a/z.json", r#"{"actors":[{}]}"#),
        node(
            "a/y.json",
            r#"{"navigations":[{"destination":"x"}],"actors":[{}]}"#,
        ),
        node(
            "a/x.json",
            r#"{"navigations":[{"destination":"y"}],"actors":[{}]}"#,
        ),
    ];

    assert_eq!(ids(&group_nodes(nodes)), [vec!["x", "y"], vec!["z"]]);
}

#[test]
fn a_transition_nobody_leads_into_does_not_join_the_loop() {
    let nodes = vec![
        node("a/x.json", r#"{"actors":[{}]}"#),
        node("b/t.json", r#"{"destination":"x","actors":[{}]}"#),
    ];

    assert_eq!(sizes(nodes), [1, 1]);
}

#[test]
fn different_furniture_with_the_same_cast_do_not_join() {
    let nodes = vec![
        node(
            "a/x.json",
            r#"{"navigations":[{"destination":"y"}],"furniture":"chair","actors":[{}]}"#,
        ),
        node("a/y.json", r#"{"furniture":"doublebed","actors":[{}]}"#),
    ];

    assert_eq!(sizes(nodes), [1, 1]);
}

#[test]
fn same_furniture_and_cast_join_when_entered() {
    let nodes = vec![
        node(
            "a/z.json",
            r#"{"navigations":[{"destination":"x"}],"furniture":"chair","actors":[{}]}"#,
        ),
        node(
            "a/x.json",
            r#"{"navigations":[{"destination":"y"}],"furniture":"chair","actors":[{}]}"#,
        ),
        node("a/y.json", r#"{"furniture":"Chair","actors":[{}]}"#),
    ];

    assert_eq!(sizes(nodes), [2, 1]);
}
