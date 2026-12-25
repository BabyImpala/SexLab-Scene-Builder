//! Stage actions -> position tags.
//!
//! Who is `actor` and who is `target` follows OStim's own action files: in `blowjob` the actor is
//! the mouth, in `vaginalsex` the actor is the penis. An action without a tag of its own takes the
//! closest one (fingering is a handjob, a thighjob is grinding). Holding, groping of non-genitals,
//! spanking and the like add nothing. An action on oneself gives that position both tags.

use serde_json::Value;

use crate::definitions::InterType::{self, *};
use crate::project::ostim::expressions::ActionDefs;
use crate::project::package::scene::position::Position;

/// The tags `action` gives its actor and its target. Includes OStim's aliases, for when no action
/// files are loaded.
fn pair(action: &str) -> Option<(InterType, InterType)> {
    Some(match action {
        "vaginalsex" | "sex" | "vaginaltoying" | "toying" => (aVaginal, pVaginal),
        "analsex" | "anal" | "analtoying" => (aAnal, pAnal),
        "blowjob" | "bj" | "bjob" | "blowj" | "suckingdick" | "suckingpenis" | "suckdick"
        | "suckpenis" => (aOral, pOral),
        "vulvaleating" | "clitoraleating" | "cunnilingus" | "vaginaleating" | "vulvallicking"
        | "clitorallicking" | "lickclitoris" | "lickingclitoris" | "lickingpussy"
        | "lickingvagina" | "lickingvulva" | "lickpussy" | "lickvagina" | "lickvulva"
        | "vaginallicking" => (aOral, pOral),
        "testicularlicking" | "lickingscrotum" | "lickingtesticle" | "lickingtesticles"
        | "lickscrotum" | "licktesticle" | "licktesticles" => (aOral, pOral),
        "deepthroating" | "deepthroat" => (aDeepthroat, pDeepthroat),
        "penilelicking" | "lickdick" | "lickpenis" | "lickingdick" | "lickingpenis" => {
            (aLickingShaft, pLickingShaft)
        }
        // Hands (or a tail) working a partner.
        "handjob" | "handj" | "hj" | "tailjob" | "tailj" | "vaginalfingering" | "fingering"
        | "fingeringvagina" | "fingervagina" | "analfingering" | "fingeringanus" | "fingeranus"
        | "oralfingering" | "vaginalfisting" | "fisting" | "analfisting" | "vulvalrubbing"
        | "clitoralrubbing" | "rubbingclit" | "rubbingclitoris" | "rubclit" | "rubclitoris"
        | "rubbingvulva" | "rubvulva" | "vaginalrubbing" | "femalemasturbation"
        | "malemasturbation" | "gropingtesticles" => (aHandJob, pHandJob),
        "anallicking" | "lickanus" | "lickinganus" | "rimjob" | "analeating" | "anilingus"
        | "rimj" | "rj" => (aOral, pOral),
        "vaginaltailsex" => (aVaginal, pVaginal),
        "analtailsex" => (aAnal, pAnal),
        "boobjob" | "boj" | "boobj" | "breastj" | "breastjob" | "titj" | "titjob" => {
            (aBoobJob, pBoobJob)
        }
        "footjob" | "feetj" | "feetjob" | "fj" | "footj" => (aFootJob, pFootJob),
        "buttjob" | "buj" | "buttj" | "grindingpenis" | "grinddick" | "grindingdick"
        | "grindpenis" | "thighjob" | "thighj" | "grindingthigh" | "grindthigh"
        | "grindingfoot" | "grindfoot" | "grindingobject" | "tribbing" => (aGrinding, pGrinding),
        "kissingfoot" | "kissfeet" | "kissfoot" | "kissingfeet" => (aSuckingToes, pSuckingToes),
        "facial" | "cumonface" => (aFacial, pFacial),
        "kissing" | "kiss" | "frenchkissing" | "frenchkiss" | "kissingneck" | "kissingcheek"
        | "kissinghand" => (bKissing, bKissing),
        _ => return None,
    })
}

/// Every `(position index, tag)` that `actions` stand for, without duplicates. A missing actor is
/// position 0 and a missing target is the actor.
pub fn action_tags(actions: &[Value], defs: &ActionDefs) -> Vec<(usize, InterType)> {
    let mut tags = Vec::new();
    for action in actions {
        let Some(name) = action.get("type").and_then(Value::as_str) else {
            continue;
        };
        let Some((for_actor, for_target)) = pair(&defs.canonical(name)) else {
            continue;
        };
        let actor = action.get("actor").and_then(Value::as_u64).unwrap_or(0);
        let target = action.get("target").and_then(Value::as_u64).unwrap_or(actor);
        // An object is not a position, so grinding on one gives the actor's tag alone.
        let target_tag =
            (!name.eq_ignore_ascii_case("grindingobject")).then_some((target as usize, for_target));
        for tag in [Some((actor as usize, for_actor)), target_tag].into_iter().flatten() {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
    }
    tags
}

/// Updates position tags after the actions changed from `before` to `after`. Only tags that the
/// change affects are touched, so tags set by hand stay unless their action is removed.
pub fn sync_action_tags(
    positions: &mut [Position],
    before: &[Value],
    after: &[Value],
    defs: &ActionDefs,
) {
    let old = action_tags(before, defs);
    let new = action_tags(after, defs);
    for &(index, tag) in old.iter().filter(|t| !new.contains(t)) {
        if let Some(position) = positions.get_mut(index) {
            position.remove_inter_tag(tag);
        }
    }
    for &(index, tag) in new.iter().filter(|t| !old.contains(t)) {
        if let Some(position) = positions.get_mut(index) {
            position.add_inter_tag(tag);
        }
    }
}
