use std::collections::HashMap;

use scene_builder_core::project::fnis::parse::*;

#[test]
fn parses_classic_o_line_anim_objects() {
    let text = r#"
Version V1.0

s -o,AVbHumanoidFootIKDisable B_Billyy_ChairDildo_A1_S1 Billyy_ChairDildo_A1_S1.hkx AOChairA AOShockyDogDildoB
+ -o B_Billyy_ChairDildo_A1_S2 Billyy_ChairDildo_A1_S2.hkx AOChairA AOShockyDogDildoB
b -md yhd9plain_a1 plain_a1.hkx
"#;
    let map = parse_fnis_list(text);
    assert_eq!(map.len(), 2);
    let a1 = map.get("b_billyy_chairdildo_a1_s1").unwrap();
    assert_eq!(
        a1.anim_objs,
        vec!["AOChairA".to_string(), "AOShockyDogDildoB".to_string()]
    );
    assert!(map.get("yhd9plain_a1").is_none());
}

#[test]
fn parses_slsb_b_line_with_hash_event() {
    let text = "b -o,md yhd9sap_highbenchfuck_a1 sap_highbenchfuck_a1.hkx sap_highbench\r\n";
    let map = parse_fnis_list(text);
    let e = map.get("yhd9sap_highbenchfuck_a1").unwrap();
    assert_eq!(e.anim_objs, vec!["sap_highbench".to_string()]);
}

#[test]
fn lookup_strips_slsb_hash_prefix() {
    let mut map = HashMap::new();
    map.insert(
        "b_billyy_chairdildo_a1_s1".into(),
        FnisAnimObjects {
            anim_objs: vec!["AOChairA".into()],
        },
    );
    let hit = lookup_fnis_objects_in(
        &map,
        &fnis_tail_index(&map),
        "yhd9B_Billyy_ChairDildo_A1_S1",
    )
    .unwrap();
    assert_eq!(hit.0, "b_billyy_chairdildo_a1_s1");
    assert_eq!(hit.1.anim_objs, vec!["AOChairA".to_string()]);
}

#[test]
fn event_files_map_event_to_differently_named_file() {
    let text = "Version V1.0\r\n\r\ns -a,Tn Anubs_ABG_A1_S1 ABG_A1_S1.hkx \r\n+ Anubs_ABG_A1_S2 ABG_A1_S2.hkx \r\n";
    let pairs = parse_fnis_event_files(text);
    assert_eq!(
        pairs,
        vec![
            ("anubs_abg_a1_s1".to_string(), "ABG_A1_S1".to_string()),
            ("anubs_abg_a1_s2".to_string(), "ABG_A1_S2".to_string()),
        ]
    );
}

#[test]
fn anim_files_keep_footik_token_and_each_lines_own_options() {
    let text = "Version V1.0\r\n\r\ns -o,AVbHumanoidFootIKDisable,md NCK_A1_S1 NCK_A1_S1.hkx AOBed\r\n+ -a,Tn NCK_A1_S2 NCK_A1_S2.hkx\r\n";
    let files = parse_fnis_anim_files(text);
    assert_eq!(files.len(), 2);
    // `o` is derived from AnimObjects and dropped; AVb stays in the option list.
    assert_eq!(
        files[0].options,
        vec!["AVbHumanoidFootIKDisable".to_string(), "md".to_string()]
    );
    assert_eq!(files[1].options, vec!["a".to_string(), "Tn".to_string()]);
}
