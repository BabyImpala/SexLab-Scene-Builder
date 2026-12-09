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

    // Event table: 11 fixed + one entry per stage slot (3 for seq1, 2 for
    // seq2, where stage 1 of each sequence is merged with its REENTER event
    // in that same slot) + one *plain* (non-REENTER) stage-1 name per
    // sequence (2) + one `<last_stage_event>_DONE` per sequence (2) - the
    // plain name is a separate registration from `_REENTER`, used by
    // `FNIS_RootBehavior`'s root-level wildcard to enter the sequence from
    // outside, while `_REENTER` is used only by the sequence's own internal
    // local-wildcard array. `_DONE` is registered but unreferenced in the
    // graph (external SKSE/Papyrus hookup only). 11 + 5 + 2 + 2 = 20.
    let event_count = 11 + 3 + 2 + 2 + 2;
    assert!(
        xml.contains(&format!(
            r#"<hkparam name="eventNames" numelements="{event_count}">"#
        )),
        "event table must contain 11 fixed + 5 stage slots + 2 plain stage-1 names + 2 _DONE names"
    );
    assert!(xml.contains("<hkcstring>Pack_Anim_A1_S2</hkcstring>"));
    assert!(xml.contains("<hkcstring>Pack_Anim_A1_S1_REENTER</hkcstring>"));
    // The plain (non-REENTER) stage-1 name IS now registered separately,
    // for the root-level wildcard to fire on.
    assert!(xml.contains("<hkcstring>Pack_Anim_A1_S1</hkcstring>"));
    assert!(xml.contains("<hkcstring>Pack_Anim_A2_S1</hkcstring>"));
    // `_DONE` events, one per sequence, keyed off each sequence's last stage.
    assert!(xml.contains("<hkcstring>Pack_Anim_A1_S3_DONE</hkcstring>"));
    assert!(xml.contains("<hkcstring>Pack_Anim_A2_S2_DONE</hkcstring>"));

    // Sequence containers named after the first stage event.
    assert!(xml.contains("Pack_Anim_A1_S1_SARoot"), "{xml}");
    assert!(xml.contains("Pack_Anim_A1_S1_StM"), "{xml}");
    assert!(xml.contains("Animations\\Pack\\Pack_Anim_A2_S2.hkx"));

    // Sequence-bearing lists have no "FNISIdles" wrapper: FNIS_RootBehavior holds
    // every sequence's SARoot state directly.
    assert!(xml.contains("FNIS_RootBehavior"));
    // 2 sequences → 2 wildcard transitions entering FNIS_RootBehavior (one per
    // sequence), keyed on its PLAIN stage-1 event (not `_REENTER` - that name
    // is used only by the sequence's own internal local-wildcard array, see
    // Bug 3), and carrying `FLAG_TO_NESTED_STATE_ID_IS_VALID` in addition to
    // the usual global/local/disable-condition flags.
    let wildcards = xml.matches("FLAG_IS_GLOBAL_WILDCARD").count();
    assert_eq!(
        wildcards, 2,
        "only sequence-start transitions are wildcards"
    );
    assert_eq!(
        xml.matches(
            "<hkparam name=\"flags\">FLAG_TO_NESTED_STATE_ID_IS_VALID|FLAG_IS_LOCAL_WILDCARD|FLAG_IS_GLOBAL_WILDCARD|FLAG_DISABLE_CONDITION</hkparam>"
        )
        .count(),
        2,
        "root-level wildcard transitions must carry FLAG_TO_NESTED_STATE_ID_IS_VALID"
    );
    // One local-wildcard stage transition per stage slot: 3 (seq1) + 2 (seq2) = 5.
    // (`local_wildcard_transition`'s actual flags string is
    // `FLAG_IS_LOCAL_WILDCARD|FLAG_DISABLE_CONDITION`, not bare
    // `FLAG_DISABLE_CONDITION` - this assertion never matched anything
    // before; it was just masked by the earlier panic on the event-table
    // assertion, since `assert!`/`assert_eq!` abort the test on first
    // failure, so this line was never actually reached/checked until now.)
    assert_eq!(
        xml.matches(
            "<hkparam name=\"flags\">FLAG_IS_LOCAL_WILDCARD|FLAG_DISABLE_CONDITION</hkparam>"
        )
        .count(),
        5
    );
}
