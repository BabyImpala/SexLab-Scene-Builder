use scene_builder_core::project::slanim_source::*;

#[test]
fn parses_staff_objects() {
    let src = r#"
Animation(
    id="B_FMastStaff",
    name="F Masturbation Staff",
    actor1=Female(),
		a1_stage_params=[
		Stage(1,  object="AO_BStaff2", animvars="AVbHumanoidFootIKDisable"),
		Stage(2,  object="AO_BStaff2"),	
		Stage(3,  object="AO_BStaff2 AOMBallMNodeR AO_BMCsA"),
    ],		
)
"#;
    let anims = parse_slanim_source(src).unwrap();
    assert_eq!(anims.len(), 1);
    let a = &anims[0];
    assert_eq!(a.id, "B_FMastStaff");
    let stages = a.stage_objects.get(&1).unwrap();
    assert_eq!(stages.get(&1).unwrap(), "AO_BStaff2");
    assert_eq!(
        stages.get(&3).unwrap(),
        "AO_BStaff2 AOMBallMNodeR AO_BMCsA"
    );
    assert_eq!(
        spaced_anim_objs_to_csv(stages.get(&3).unwrap()),
        "AO_BStaff2,AOMBallMNodeR,AO_BMCsA"
    );
}

#[test]
fn parses_actor_level_object() {
    let src = r#"
Animation(
    id="B_ACG",
    name="Armbinder Cowgirl",
    actor1=Female(add_cum=Vaginal, object="AO_BArmbinder"),
			a1_stage_params=[
		Stage(1,  animvars="AVbHumanoidFootIKDisable"),
    ],		
    actor2=Male(strap_on=True),
)
"#;
    let anims = parse_slanim_source(src).unwrap();
    assert_eq!(anims[0].actor_objects.get(&1).unwrap(), "AO_BArmbinder");
    assert!(anims[0].actor_objects.get(&2).is_none());
}

#[test]
fn parses_billyy_human_reference_if_present() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Billyy_Human.txt");
    if !path.exists() {
        return;
    }
    let anims = parse_slanim_source_file(&path).unwrap();
    assert_eq!(anims.len(), 128);
    let staff = anims.iter().find(|a| a.id == "B_FMastStaff").unwrap();
    assert_eq!(
        staff.stage_objects.get(&1).unwrap().get(&3).unwrap(),
        "AO_BStaff2 AOMBallMNodeR AO_BMCsA"
    );
}

#[test]
fn parses_billyy_dd_reference_if_present() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Billyy_HumanDD.txt");
    if !path.exists() {
        return;
    }
    let anims = parse_slanim_source_file(&path).unwrap();
    assert_eq!(anims.len(), 60);
    let acg = anims.iter().find(|a| a.id == "B_ACG").unwrap();
    assert_eq!(acg.actor_objects.get(&1).unwrap(), "AO_BArmbinder");
}
