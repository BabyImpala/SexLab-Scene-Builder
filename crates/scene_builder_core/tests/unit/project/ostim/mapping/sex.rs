use super::*;

#[test]
fn intended_sex_round_trips() {
    assert_eq!(intended_to_sex(Some("FEMALE")), Sex::female());
    assert_eq!(intended_to_sex(Some("male")), Sex::male());
    assert_eq!(intended_to_sex(Some("any")), Sex::all());
    assert_eq!(intended_to_sex(Some("other")), Sex::all());
    assert_eq!(intended_to_sex(None), Sex::all());
    for sex in [Sex::male(), Sex::female(), Sex::all()] {
        assert_eq!(intended_to_sex(Some(sex_to_intended(&sex))), sex);
    }
}
