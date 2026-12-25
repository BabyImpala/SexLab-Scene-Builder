use super::*;

#[test]
fn reads_both_event_styles() {
    assert_eq!(actor_event("Anim", 0), "Anim_0");
    assert_eq!(strip_actor_index("Anim_1"), Some(("Anim", 1)));
    assert_eq!(strip_actor_index("Anim_A1_S1"), None);
    assert_eq!(animation_base("Anim_A1_S2").as_deref(), Some("Anim"));
    assert_eq!(animation_base("Anim_0").as_deref(), Some("Anim"));
    assert_eq!(animation_base("Anim"), None);
}

#[test]
fn keeps_the_ostim_prefix() {
    assert_eq!(ostim_id("OStimFoo", "x"), "OStimFoo");
    assert_eq!(ostim_id("My Bed", "x"), "My_Bed");
}
