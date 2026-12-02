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
