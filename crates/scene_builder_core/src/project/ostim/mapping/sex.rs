//! OStim `intendedSex` <-> project sex.

use crate::definitions::Sex;

/// Any string other than `male` or `female` means any sex.
pub fn intended_to_sex(intended: Option<&str>) -> Sex {
    match intended {
        Some(s) if s.eq_ignore_ascii_case("male") => Sex::male(),
        Some(s) if s.eq_ignore_ascii_case("female") => Sex::female(),
        _ => Sex::all(),
    }
}

pub fn sex_to_intended(sex: &Sex) -> &'static str {
    if *sex == Sex::male() {
        "male"
    } else if *sex == Sex::female() {
        "female"
    } else {
        "any"
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/project/ostim/mapping/sex.rs"]
mod tests;
