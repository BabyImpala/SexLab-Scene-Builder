use super::*;

#[test]
fn parse_pplus_md() {
    let lines = parse_animlist(
        "b -md ct62B_Chaur_B_CageD_A2_S1 Chaur_B_CageD_A2_S1.hkx\nb -o,md,a,Tn ev file.hkx AO1 AO2\n",
    )
    .unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].anim_type, "b");
    assert!(lines[0].has_opt("md"));
    assert_eq!(lines[0].event, "ct62B_Chaur_B_CageD_A2_S1");
    assert!(lines[1].has_anim_objects());
    assert!(lines[1].is_acyclic());
    assert!(lines[1].has_tn());
    assert_eq!(lines[1].anim_objects, vec!["AO1", "AO2"]);
}

#[test]
fn parse_classic_sequence_lines() {
    let lines = parse_animlist(
        "s -AVbHumanoidFootIKDisable Pack_Anim_A1_S1 Pack_Anim_A1_S1.hkx\r\n+ Pack_Anim_A1_S2 Pack_Anim_A1_S2.hkx\r\n+ Pack_Anim_A1_S3 Pack_Anim_A1_S3.hkx\r\n",
    )
    .unwrap();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].anim_type, "s");
    assert_eq!(lines[1].anim_type, "+");
    assert_eq!(lines[2].anim_type, "+");
    assert!(lines[0].has_opt("AVbHumanoidFootIKDisable"));
    assert!(lines[1].options.is_empty());
    assert_eq!(lines[0].file_stem(), "Pack_Anim_A1_S1");
}

#[test]
fn sequence_xml_groups_stages_and_routes_events() {
    use super::super::race_events::fixed_events_for_race;
    use super::super::xml_graph::{build_sequence_behavior_xml, SequenceAnim};

    let lines = parse_animlist(
        "s -AVbHumanoidFootIKDisable Pack_Anim_A1_S1 Pack_Anim_A1_S1.hkx\r\n+ Pack_Anim_A1_S2 Pack_Anim_A1_S2.hkx\r\n+ Pack_Anim_A1_S3 Pack_Anim_A1_S3.hkx\r\ns Pack_Anim_A2_S1 Pack_Anim_A2_S1.hkx\r\n+ Pack_Anim_A2_S2 Pack_Anim_A2_S2.hkx\r\n",
    )
    .unwrap();
    let seqs: Vec<SequenceAnim> = super::super::generate::group_sequence_lines(&lines).unwrap();
    assert_eq!(seqs.len(), 2);
    assert_eq!(seqs[0].len(), 3);
    assert_eq!(seqs[1].len(), 2);

    let fixed = fixed_events_for_race("character");
    let xml = build_sequence_behavior_xml("Pack", &seqs, &fixed);

    // Event table: 11 fixed + one entry per stage slot (3 for seq1, 2 for seq2);
    // stage 1 of each sequence is merged with its REENTER event (same slot, see
    // `build_sequence_behavior_xml`'s doc comment), so there's no separate bare
    // `_S1` event alongside `_S1_REENTER` - 16 total, not 18.
    let event_count = 11 + 3 + 2;
    assert!(
        xml.contains(&format!(
            r#"<hkparam name="eventNames" numelements="{event_count}">"#
        )),
        "event table must contain 11 fixed + 3 seq1 stage slots + 2 seq2 stage slots"
    );
    assert!(xml.contains("<hkcstring>Pack_Anim_A1_S2</hkcstring>"));
    assert!(xml.contains("<hkcstring>Pack_Anim_A1_S1_REENTER</hkcstring>"));
    // No separate bare `_S1` event - stage 1 only exists as `_S1_REENTER`.
    assert!(!xml.contains("<hkcstring>Pack_Anim_A1_S1</hkcstring>"));

    // Sequence containers named after the first stage event.
    assert!(xml.contains("Pack_Anim_A1_S1_SARoot"), "{xml}");
    assert!(xml.contains("Pack_Anim_A1_S1_StM"), "{xml}");
    assert!(xml.contains("Animations\\Pack\\Pack_Anim_A2_S2.hkx"));

    // Sequence-bearing lists have no "FNISIdles" wrapper: FNIS_RootBehavior holds
    // every sequence's SARoot state directly.
    assert!(xml.contains("FNIS_RootBehavior"));
    // 2 sequences → 2 wildcard transitions entering FNIS_RootBehavior (one per sequence,
    // keyed on its _REENTER event).
    let wildcards = xml.matches("FLAG_IS_GLOBAL_WILDCARD").count();
    assert_eq!(
        wildcards, 2,
        "only sequence-start transitions are wildcards"
    );
    // One local-wildcard stage transition per stage slot: 3 (seq1) + 2 (seq2) = 5.
    assert_eq!(
        xml.matches("<hkparam name=\"flags\">FLAG_DISABLE_CONDITION</hkparam>")
            .count(),
        5
    );
}
