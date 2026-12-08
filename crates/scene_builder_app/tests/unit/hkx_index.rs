use super::*;

#[test]
fn keys_ignore_case_and_extension() {
    assert_eq!(key("Cowgirl_A1_S1"), "cowgirl_a1_s1");
    assert_eq!(key(" cowgirl_A1_S1.HKX "), "cowgirl_a1_s1");
}
