use super::*;

#[test]
fn types_map_to_race_keys() {
    assert_eq!(actor_type_to_race(None).as_deref(), Some("Human"));
    assert_eq!(
        actor_type_to_race(Some("Dragonpriest")).as_deref(),
        Some("Dragon Priest")
    );
    assert_eq!(
        actor_type_to_race(Some("Scrib")).as_deref(),
        Some("Ash Hopper")
    );
    assert_eq!(actor_type_to_race(Some("wolf")), None);
}

#[test]
fn race_keys_map_back_to_types() {
    assert_eq!(race_to_actor_type("Human").as_deref(), Some("npc"));
    assert_eq!(
        race_to_actor_type("Ice Wraith").as_deref(),
        Some("icewraith")
    );
    assert_eq!(race_to_actor_type("Wolf"), None);
}

#[test]
fn every_typed_race_key_round_trips() {
    for race in get_race_keys_string() {
        if let Some(actor_type) = race_to_actor_type(&race) {
            assert_eq!(actor_type_to_race(Some(&actor_type)), Some(race));
        }
    }
}
