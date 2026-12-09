use super::animlist::AnimLine;

/// A sequenced animation: one `s` line followed by its `+` continuation stages,
/// or a single `b` line treated as a one-stage sequence.
pub type SequenceAnim = Vec<AnimLine>;

/// Escape text for Havok XML element bodies / attribute values.
/// No-op for typical FNIS event names (keeps byte-identical output).
fn xml_escape(s: &str) -> String {
    if !s.bytes().any(|b| matches!(b, b'&' | b'<' | b'>' | b'"')) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

struct IdGen {
    next: u32,
}

impl IdGen {
    fn new() -> Self {
        Self { next: 1 }
    }

    fn alloc(&mut self) -> String {
        let id = self.next;
        self.next += 1;
        format!("#{id:04}")
    }
}

/// Build hk_2010.2.0-r1 XML for exclusively `b`-line AnimLists.
///
/// `fixed_events` must be the 11 race-specific FNIS reserved event names
/// (indices 0–10); animation events follow at 11+.
///
/// Object IDs and emission order follow FNIS for Modders output (black-box):
/// each anim reserves its state ID first; shared HeadTracking enter/exit are
/// created lazily on the first non-AO line; AO payloads are allocated after
/// the enter slot but emitted before the enter array; idles wildcard is
/// allocated before the blend effect but emitted after it; graph data is
/// allocated before variable/string data but emitted after them.
/// Shared AnimObject payload-cache lookup used by both `build_behavior_xml`
/// and `build_sequence_behavior_xml`. Looks up (or allocates) the
/// `hkbStringEventPayload` object id for an AnimObject name.
///
/// Comparison is case-insensitive (ASCII) — the reference treats AnimObject
/// names that differ only in casing (e.g. `Anubsquirt` / `anubsquirt`) as the
/// same object and reuses a single payload for all of them (Bug 3). The
/// cache stores (and later writes out) the *first-seen literal spelling*,
/// not a normalized form, since that's the spelling the reference keeps.
fn payload_id_for(
    payload_cache: &mut Vec<(String, String)>,
    new_payloads: &mut Vec<(String, String)>,
    ids: &mut IdGen,
    ao: &str,
) -> String {
    if let Some((_, id)) = payload_cache
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(ao))
    {
        id.clone()
    } else {
        let id = ids.alloc();
        payload_cache.push((ao.to_string(), id.clone()));
        new_payloads.push((id.clone(), ao.to_string()));
        id
    }
}

pub fn build_behavior_xml(pack_name: &str, lines: &[AnimLine], fixed_events: &[&str]) -> String {
    assert!(
        fixed_events.len() == 11,
        "FNIS fixed event table must have exactly 11 entries"
    );
    let mut ids = IdGen::new();
    let mut body = String::new();

    let root_id = ids.alloc();
    let graph_id = ids.alloc();
    let root_sm_id = ids.alloc();
    let idles_state_id = ids.alloc();
    let idles_sm_id = ids.alloc();

    let mut shared_enter_id: Option<String> = None;
    let mut shared_exit_id: Option<String> = None;
    let mut state_ids = Vec::new();
    let mut payload_cache: Vec<(String, String)> = Vec::new(); // (ao name, object id)

    for (state_index, line) in lines.iter().enumerate() {
        // FNIS reserves the state object ID before any of that anim's children.
        let state_id = ids.alloc();
        state_ids.push(state_id.clone());

        let mode = if line.is_acyclic() {
            "MODE_SINGLE_PLAY"
        } else {
            "MODE_LOOPING"
        };
        let clip_name = xml_escape(&format!("{}_{}", pack_name, line.file_stem()));
        let anim_path = xml_escape(&format!(r"Animations\{}\{}", pack_name, line.file));

        if line.has_anim_objects() {
            // enter ID reserved before new payloads (enter_id < first new payload).
            let enter_id = ids.alloc();
            let mut new_payloads: Vec<(String, String)> = Vec::new();
            let mut enter_events: Vec<(i32, Option<String>)> = vec![(4, None)];
            for ao in &line.anim_objects {
                let payload_id =
                    payload_id_for(&mut payload_cache, &mut new_payloads, &mut ids, ao);
                enter_events.push((2, Some(payload_id.clone())));
                enter_events.push((3, Some(payload_id)));
            }
            let exit_id = ids.alloc();

            let triggers_ref = if line.is_acyclic() || line.has_tn() {
                let trig_id = ids.alloc();
                // Emit triggers after enter/exit, before clip (md+a packs).
                for (pid, name) in &new_payloads {
                    body.push_str(&string_payload(pid, &xml_escape(name)));
                }
                body.push_str(&event_prop_array(&enter_id, &enter_events));
                body.push_str(&event_prop_array(&exit_id, &[(5, None), (1, None)]));
                body.push_str(&empty_clip_trigger_array(&trig_id));
                trig_id
            } else {
                for (pid, name) in &new_payloads {
                    body.push_str(&string_payload(pid, &xml_escape(name)));
                }
                body.push_str(&event_prop_array(&enter_id, &enter_events));
                body.push_str(&event_prop_array(&exit_id, &[(5, None), (1, None)]));
                "null".to_string()
            };

            let clip_id = ids.alloc();
            body.push_str(&clip_generator(
                &clip_id,
                &clip_name,
                &anim_path,
                &triggers_ref,
                mode,
            ));
            body.push_str(&state_info(
                &state_id,
                &enter_id,
                &exit_id,
                &clip_id,
                &xml_escape(&line.event),
                state_index as i32,
                "null",
            ));
        } else {
            let (enter_id, exit_id, emit_shared) = match (&shared_enter_id, &shared_exit_id) {
                (Some(e), Some(x)) => (e.clone(), x.clone(), false),
                _ => {
                    let e = ids.alloc();
                    let x = ids.alloc();
                    shared_enter_id = Some(e.clone());
                    shared_exit_id = Some(x.clone());
                    (e, x, true)
                }
            };

            let triggers_ref = if line.is_acyclic() || line.has_tn() {
                let trig_id = ids.alloc();
                if emit_shared {
                    body.push_str(&event_prop_array(&enter_id, &[(4, None)]));
                    body.push_str(&event_prop_array(&exit_id, &[(5, None)]));
                }
                body.push_str(&empty_clip_trigger_array(&trig_id));
                trig_id
            } else {
                if emit_shared {
                    body.push_str(&event_prop_array(&enter_id, &[(4, None)]));
                    body.push_str(&event_prop_array(&exit_id, &[(5, None)]));
                }
                "null".to_string()
            };

            let clip_id = ids.alloc();
            body.push_str(&clip_generator(
                &clip_id,
                &clip_name,
                &anim_path,
                &triggers_ref,
                mode,
            ));
            body.push_str(&state_info(
                &state_id,
                &enter_id,
                &exit_id,
                &clip_id,
                &xml_escape(&line.event),
                state_index as i32,
                "null",
            ));
        }
    }

    // Wildcard transition array ID before blend; emit blend then wildcard.
    let wildcard_id = ids.alloc();
    let blend_id = ids.alloc();
    body.push_str(&blend_transition(&blend_id));

    let mut transitions = String::new();
    for (i, _) in lines.iter().enumerate() {
        let event_id = fixed_events.len() as i32 + i as i32;
        transitions.push_str(&wildcard_transition(&blend_id, event_id, i as i32, false));
    }
    body.push_str(&transition_array(&wildcard_id, lines.len(), &transitions));

    let states_list = state_ids.join(" ");
    body.push_str(&state_machine(
        &idles_sm_id,
        "FNISIdlesBehavior",
        1, // FNIS always starts Idles SM at state 1 (observed across reference packs)
        &states_list,
        lines.len(),
        &wildcard_id,
    ));

    body.push_str(&state_info(
        &idles_state_id,
        "null",
        "null",
        &idles_sm_id,
        "FNISIdles",
        0,
        "null",
    ));

    let root_wildcard_id = ids.alloc();
    body.push_str(&transition_array(&root_wildcard_id, 0, ""));

    body.push_str(&state_machine(
        &root_sm_id,
        "FNIS_RootBehavior",
        0,
        &idles_state_id,
        1,
        &root_wildcard_id,
    ));

    // Graph data ID before var/string; emit var, string, then graph data.
    let graph_data_id = ids.alloc();
    let var_values_id = ids.alloc();
    let string_data_id = ids.alloc();

    let variables: Vec<(String, &str)> = vec![
        ("bAnimationDriven".to_string(), "VARIABLE_TYPE_BOOL"),
        ("IsFNIS".to_string(), "VARIABLE_TYPE_INT32"),
    ];
    body.push_str(&variable_value_set(&var_values_id, &variables));

    let mut event_names = fixed_events
        .iter()
        .map(|s| s.to_string())
        .collect::<Vec<_>>();
    for line in lines {
        event_names.push(line.event.clone());
    }
    body.push_str(&string_data(&string_data_id, &event_names, &variables));
    body.push_str(&graph_data(
        &graph_data_id,
        &var_values_id,
        &string_data_id,
        event_names.len(),
        &variables,
    ));

    body.push_str(&behavior_graph(&graph_id, &root_sm_id, &graph_data_id));
    body.push_str(&root_container(&root_id, &graph_id));

    format!(
        r#"<?xml version="1.0" encoding="ascii"?>
<hkpackfile classversion="8" contentsversion="hk_2010.2.0-r1" toplevelobject="{root_id}">

	<hksection name="__data__">

{body}
	</hksection>

</hkpackfile>
"#
    )
}

/// Build hk_2010.2.0-r1 XML for sequenced AnimLists (`s` + `+` lines);
/// single `b` lines are accepted as one-stage sequences).
///
/// Structure confirmed against a real FNIS.exe output file
/// (`FNIS_NCK30_Behavior.hkx`) — NOT the Pandora Behaviour Engine C# source,
/// which has no working implementation for `s`/`+` lines at all (its
/// `BasicAnimation.BuildBehavior` is a no-op for that type; its clip-trigger
/// flag logic is dead code).
///
/// - `FNIS_RootBehavior` holds every sequence's state directly in its
///   `states` array (no intermediate "FNISIdles" wrapper state for
///   sequence-bearing lists),
/// - each sequence is one top-level state (`<start_event>_SARoot`) whose
///   generator is a nested `<start_event>_StM` state machine,
/// - stage 1 and "reenter" are the SAME state, named `<start_event>_REENTER`,
///   whose clip is stage 1's animation (there is no separate stage-1 state),
/// - every state inside one sequence's `_StM` shares ONE
///   `hkbStateMachineTransitionInfoArray` by reference: one entry per stage,
///   each keyed on that stage's own event and flagged local-wildcard, so any
///   stage's event can be fired while any other stage of the sequence is
///   active,
/// - clip triggers play no role in advancement (every observed clip's
///   `triggers` is `null`); advancement is purely event-driven from outside
///   the graph (script/quest/etc. firing the next stage's event),
/// - the merged stage-1/REENTER state fires `HeadTrackingOff` (event 4) on
///   enter; only the last stage fires `HeadTrackingOn` (event 5) on exit;
///   middle stages fire neither,
/// - `FNIS_RootBehavior`'s own wildcard transitions enter each sequence via
///   its PLAIN, un-suffixed stage-1 event (a separate registration from
///   `_REENTER` - see the event-table doc note below), one full
///   (global+local, plus `FLAG_TO_NESTED_STATE_ID_IS_VALID`) wildcard
///   transition per sequence. `_REENTER` itself is fired only from inside
///   the sequence's own local-wildcard array, never by the root.
///
/// Every sequence's `SARoot` state's `generator` is wrapped, whether or not
/// its stage-1 (`s`) line carries a `-AV<varname>` option (e.g.
/// `-AVbHumanoidFootIKDisable`):
/// `SARoot -> hkbModifierGenerator("<base>_MG") -> { modifier: BSIsActiveModifier("<base>_IsActive")
/// (variableBindingSet binds bIsActive0 to the AV variable and bIsActive1 to
/// `bAnimationDriven` when present; with no `-AV` option, bIsActive0 binds
/// only to `bAnimationDriven` and there is no bIsActive1 binding), generator:
/// the sequence's `_StM` (unchanged) }`. Confirmed against a second reference
/// sample (`FNIS_NCK30_Behavior.hkx`, every sequence using `-AV`) and against
/// the one no-option sequence in the `FNIS_Anubs_Human_List.txt` sample
/// (`Anubs_D6B_A2_S1`), which still carries the wrapper. Each distinct AV
/// variable name used anywhere in the list adds one `VARIABLE_TYPE_BOOL`
/// entry to the behavior's variable table (after the 2 fixed variables),
/// shared by every sequence that references it.
///
/// AnimObjects (`-o`) on sequence stages: a stage carrying `-o` gets its own
/// private `enterNotifyEvents`/`exitNotifyEvents` array (events `AnimObjLoad`
/// / `AnimObjDraw` per AO, keyed to a GLOBAL (whole-behavior, not
/// per-sequence) `hkbStringEventPayload` cache keyed by AO name), regardless
/// of whether it's stage 0, a middle stage, or the last stage — unlike the
/// non-AO case, where only stage 0 gets an enter array and only the last
/// stage gets an exit array. `HeadTrackingOff`/`HeadTrackingOn` still ride
/// along inside that private array when the AO stage is also first/last.
/// Clip `triggers` stays `null` for every sequence stage, AO or not (no
/// reference sample combining `-o` with `a`/`tn` inside a sequence has been
/// found to contradict this).
///
/// Event table: the 11 race-specific fixed events (indices 0–10), then per
/// sequence: `<stage1_event>_REENTER`, `<stage2_event>`, `<stage3_event>`, ...
/// First `stateId` of the sequence SARoot states in FNIS_RootBehavior; the root
/// wildcard `toStateId`s use the same numbering. Confirmed as 99 on two
/// sequence-only reference packs (NCK30: 80 seqs, Billyy: 106 seqs). Not yet
/// checked on a pack that mixes in `b`-lines, and its origin is unknown.
const ROOT_STATE_ID_BASE: i32 = 99;

pub fn build_sequence_behavior_xml(
    pack_name: &str,
    sequences: &[SequenceAnim],
    fixed_events: &[&str],
) -> String {
    assert!(
        fixed_events.len() == 11,
        "FNIS fixed event table must have exactly 11 entries"
    );

    fn stage_event_name(seq: &SequenceAnim, stage_index: usize) -> String {
        if stage_index == 0 {
            format!("{}_REENTER", seq[0].event)
        } else {
            seq[stage_index].event.clone()
        }
    }

    fn register_event(
        name: String,
        event_names: &mut Vec<String>,
        event_ids: &mut std::collections::HashMap<String, i32>,
    ) -> i32 {
        if let Some(&id) = event_ids.get(&name) {
            return id;
        }
        let id = event_names.len() as i32;
        event_names.push(name.clone());
        event_ids.insert(name, id);
        id
    }

    let mut ids = IdGen::new();
    let mut body = String::new();

    let root_id = ids.alloc();
    let graph_id = ids.alloc();
    let root_sm_id = ids.alloc();
    let blend_id = ids.alloc();
    body.push_str(&blend_transition(&blend_id));

    // Event table: fixed events, then per sequence its REENTER-named stage-1
    // event followed by each continuation stage's own event, in order.
    let mut event_names: Vec<String> = fixed_events.iter().map(|s| s.to_string()).collect();
    let mut event_ids: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
    for (i, name) in event_names.iter().enumerate() {
        event_ids.insert(name.clone(), i as i32);
    }
    for seq in sequences {
        if seq.is_empty() {
            continue;
        }
        for stage_index in 0..seq.len() {
            register_event(
                stage_event_name(seq, stage_index),
                &mut event_names,
                &mut event_ids,
            );
        }
    }
    // Plain (non-`_REENTER`) stage-1 event name, one per sequence, registered
    // as its own block after every sequence's stage events. This is a
    // SEPARATE event from `<event>_REENTER` (used only by the local wildcard
    // inside the sequence's own `_StM`): the plain name is what
    // `FNIS_RootBehavior`'s root-level wildcard fires on to enter the
    // sequence from outside (wired up in Bug 3). Confirmed via the
    // reference's event-name string table ordering.
    for seq in sequences {
        if seq.is_empty() {
            continue;
        }
        register_event(seq[0].event.clone(), &mut event_names, &mut event_ids);
    }
    // `<last_stage_event>_DONE`, one per sequence, registered as the final
    // block. Confirmed unreferenced by any object in the graph (no
    // transition, clip, or event array ever uses its id) — it exists purely
    // so the event name itself is registered, presumably for external
    // (SKSE/Papyrus) use.
    for seq in sequences {
        if seq.is_empty() {
            continue;
        }
        let last_event = &seq[seq.len() - 1].event;
        register_event(
            format!("{last_event}_DONE"),
            &mut event_names,
            &mut event_ids,
        );
    }

    // Behavior-graph variable table: the 2 fixed variables, plus one
    // VARIABLE_TYPE_BOOL entry per distinct `-AV<name>` seen below.
    let mut variables: Vec<(String, &'static str)> = vec![
        ("bAnimationDriven".to_string(), "VARIABLE_TYPE_BOOL"),
        ("IsFNIS".to_string(), "VARIABLE_TYPE_INT32"),
    ];
    let mut variable_ids: std::collections::HashMap<String, i32> = std::collections::HashMap::new();
    for (i, (name, _)) in variables.iter().enumerate() {
        variable_ids.insert(name.clone(), i as i32);
    }
    fn register_variable(
        name: &str,
        variables: &mut Vec<(String, &'static str)>,
        variable_ids: &mut std::collections::HashMap<String, i32>,
    ) -> i32 {
        if let Some(&idx) = variable_ids.get(name) {
            return idx;
        }
        let idx = variables.len() as i32;
        variables.push((name.to_string(), "VARIABLE_TYPE_BOOL"));
        variable_ids.insert(name.to_string(), idx);
        idx
    }

    let mut seq_state_ids = Vec::new();
    // (entry event name, index into seq_state_ids) for the root-level wildcard.
    let mut root_entry: Vec<(String, usize)> = Vec::new();

    // HeadTrackingOff (event 4) / HeadTrackingOn (event 5) enter/exit arrays
    // are each a SINGLE object shared by reference across every sequence's
    // plain (non-AnimObject) stage-0 enter / last-stage exit in the whole
    // behavior — created lazily on first use, reused thereafter. Confirmed
    // against the reference sample: the same object id appears as
    // `enterNotifyEvents`/`exitNotifyEvents` on every AV-wrapped, non-AO
    // sequence in the file. Mirrors `build_behavior_xml`'s
    // `shared_enter_id`/`shared_exit_id` caching for its own non-AO branch.
    // AnimObject-equipped stages do NOT use this cache (they get a private
    // array carrying their AO payload events alongside 4/5).
    let mut shared_seq_enter_id: Option<String> = None;
    let mut shared_seq_exit_id: Option<String> = None;

    // AnimObject string payloads (`hkbStringEventPayload`), keyed by AO name.
    // GLOBAL across the whole behavior (every sequence), not per-sequence:
    // confirmed via the reference sample, where the same AO name used in two
    // unrelated sequences (`chair1_A2` and `MountMILF_A1`) resolves to the
    // exact same payload object. Mirrors `build_behavior_xml`'s
    // `payload_cache`, hoisted the same way (declared once, spans every
    // sequence) rather than reset per `seq`.
    let mut payload_cache: Vec<(String, String)> = Vec::new();

    for seq in sequences {
        if seq.is_empty() {
            continue;
        }
        let n = seq.len();

        // FNIS reserves the sequence's SARoot state ID before any of its children.
        let seq_state_id = ids.alloc();
        seq_state_ids.push(seq_state_id.clone());
        // Root-level entry fires on the PLAIN, un-suffixed stage-1 event
        // name (registered separately by Bug 5), not the `_REENTER` name:
        // `_REENTER` is used only by the sequence's own internal local
        // wildcard to jump back to stage 1 from within. The plain name is
        // what lets `FNIS_RootBehavior` enter the sequence fresh from
        // outside. Confirmed against the reference's root-level wildcard
        // array.
        root_entry.push((seq[0].event.clone(), seq_state_ids.len() - 1));

        // Every sequence's generator is wrapped in
        // hkbModifierGenerator/BSIsActiveModifier/hkbVariableBindingSet,
        // whether or not the stage-1 line carries a `-AV<name>` option (see
        // this fn's doc comment). IDs reserved SARoot -> MG -> BSIA -> VBS -> StM.
        let mg_id = ids.alloc();
        let bsia_id = ids.alloc();
        let vbs_id = ids.alloc();
        let av_name = seq[0].av_variable().map(|name| name.to_string());

        let seq_sm_id = ids.alloc();
        // Shared local-wildcard transitions array: one entry per stage,
        // referenced by every state in this sequence (not chained per-state).
        let trans_array_id = ids.alloc();

        let mut stage_state_ids = Vec::new();
        let mut stage_body = String::new();

        // Bug 4b: if the AnimObject set ever changes between two
        // textually-consecutive stages (an add, a drop, or a swap — not just
        // among the AO-bearing lines, but including transitions into/out of
        // a plain non-AO line), every non-last stage unequips on exit, not
        // just the stages that themselves carry AO (confirmed against
        // reference: e.g. `Anubs_Bed_P_A2`, where only stage 1 has AO but
        // every later stage still fires `AnimObjectUnequip` on exit).
        // Sequences where the AO set never changes at all (e.g.
        // `Anubs_Bed_P_A1`, same AO on every stage) only unequip on the
        // final stage's exit.
        let ao_churn = seq.windows(2).any(|w| w[0].anim_objects != w[1].anim_objects);
        let seq_has_any_ao = seq.iter().any(|l| l.has_anim_objects());

        for (stage_index, line) in seq.iter().enumerate() {
            let state_id = ids.alloc();
            stage_state_ids.push(state_id.clone());

            let mode = if line.is_acyclic() {
                "MODE_SINGLE_PLAY"
            } else {
                "MODE_LOOPING"
            };
            let clip_name = xml_escape(&format!("{}_{}", pack_name, line.file_stem()));
            let anim_path = xml_escape(&format!(r"Animations\{}\{}", pack_name, line.file));
            let state_name = xml_escape(&stage_event_name(seq, stage_index));

            let has_ao = line.has_anim_objects();
            let is_first = stage_index == 0;
            let is_last = stage_index == n - 1;

            // Per-stage AnimObject support (Bug 4). AO-ness is per-stage (per
            // `AnimLine`), not per-sequence: a stage gets its own private
            // enter/exit array carrying its AO payload events alongside
            // HeadTrackingOff/On whenever it itself has `-o` lines, no matter
            // whether it's stage 0, a middle stage, or the last stage.
            // Non-AO stages keep the plain shared single-event arrays from
            // Bug 2.
            let mut enter_events: Vec<(i32, Option<String>)> = Vec::new();
            if is_first {
                enter_events.push((4, None));
            }
            let mut new_payloads: Vec<(String, String)> = Vec::new();
            if has_ao {
                for ao in &line.anim_objects {
                    let payload_id =
                        payload_id_for(&mut payload_cache, &mut new_payloads, &mut ids, ao);
                    enter_events.push((2, Some(payload_id.clone())));
                    enter_events.push((3, Some(payload_id)));
                }
            }

            let enter = if enter_events.is_empty() {
                "null".to_string()
            } else if has_ao {
                // Private array: this stage's own AO payload events (plus
                // HeadTrackingOff if it's also stage 0), not shared with any
                // other stage.
                let id = ids.alloc();
                for (pid, name) in &new_payloads {
                    stage_body.push_str(&string_payload(pid, &xml_escape(name)));
                }
                stage_body.push_str(&event_prop_array(&id, &enter_events));
                id
            } else {
                // is_first && !has_ao: the plain shared array from Bug 2.
                match &shared_seq_enter_id {
                    Some(id) => id.clone(),
                    None => {
                        let id = ids.alloc();
                        // Shared across the whole behavior, so this goes in
                        // the outer `body`, not the per-sequence `stage_body`.
                        body.push_str(&event_prop_array(&id, &[(4, None)]));
                        shared_seq_enter_id = Some(id.clone());
                        id
                    }
                }
            };

            // Last stage: HeadTrackingOn (+ AnimObjectUnequip whenever the
            // sequence has AO anywhere, even if this exact stage doesn't).
            // Non-last stage: AnimObjectUnequip only when the sequence's
            // AnimObject set changes somewhere (Bug 4b), regardless of
            // whether this particular stage itself carries AO.
            let mut exit_events: Vec<(i32, Option<String>)> = Vec::new();
            if is_last {
                exit_events.push((5, None));
                if seq_has_any_ao {
                    exit_events.push((1, None));
                }
            } else if ao_churn {
                exit_events.push((1, None));
            }

            let exit = if exit_events.is_empty() {
                "null".to_string()
            } else if is_last && !seq_has_any_ao {
                // The only shared/deduped exit array: plain HeadTrackingOn,
                // reused across every such last stage.
                match &shared_seq_exit_id {
                    Some(id) => id.clone(),
                    None => {
                        let id = ids.alloc();
                        body.push_str(&event_prop_array(&id, &[(5, None)]));
                        shared_seq_exit_id = Some(id.clone());
                        id
                    }
                }
            } else {
                // Every other case gets its own private array, never
                // deduped/shared — confirmed against reference: every
                // AnimObjectUnequip-only array is a distinct object even
                // when its content is identical to others elsewhere.
                let id = ids.alloc();
                stage_body.push_str(&event_prop_array(&id, &exit_events));
                id
            };

            let clip_id = ids.alloc();
            stage_body.push_str(&clip_generator(
                &clip_id, &clip_name, &anim_path, "null", mode,
            ));
            stage_body.push_str(&state_info(
                &state_id,
                &enter,
                &exit,
                &clip_id,
                &state_name,
                stage_index as i32,
                &trans_array_id,
            ));
        }

        // Shared transitions array, now that every stage's event id is known.
        let mut trans_items = String::new();
        for stage_index in 0..n {
            let ev = stage_event_name(seq, stage_index);
            let event_id = event_ids.get(&ev).copied().unwrap_or(-1);
            trans_items.push_str(&local_wildcard_transition(
                &blend_id,
                event_id,
                stage_index as i32,
            ));
        }
        body.push_str(&transition_array(&trans_array_id, n, &trans_items));
        body.push_str(&stage_body);

        let states_list = stage_state_ids.join(" ");
        body.push_str(&state_machine(
            &seq_sm_id,
            &xml_escape(&format!("{}_StM", seq[0].event)),
            1, // startStateId observed as 1 in the reference sample; entry is
            // always via the explicit root-level wildcard below, so this
            // default is not normally reached.
            &states_list,
            n,
            "null",
        ));

        // SARoot's generator is always the MG wrapper around the
        // BSIsActiveModifier around the StM. With no `-AV<name>` option,
        // bIsActive0 binds only to `bAnimationDriven` (a single binding,
        // no bIsActive1), matching the reference's no-AV sequences.
        let base = xml_escape(&seq[0].event);
        let driven_index = variable_ids["bAnimationDriven"];
        let bindings: Vec<(&str, i32)> = match &av_name {
            Some(name) => {
                let av_index = register_variable(name, &mut variables, &mut variable_ids);
                vec![("bIsActive0", av_index), ("bIsActive1", driven_index)]
            }
            None => vec![("bIsActive0", driven_index)],
        };
        body.push_str(&variable_binding_set(&vbs_id, &bindings));
        body.push_str(&is_active_modifier(
            &bsia_id,
            &format!("{base}_IsActive"),
            &vbs_id,
        ));
        body.push_str(&modifier_generator(
            &mg_id,
            &format!("{base}_MG"),
            &bsia_id,
            &seq_sm_id,
        ));
        let sa_root_generator = mg_id.clone();

        body.push_str(&state_info(
            &seq_state_id,
            "null",
            "null",
            &sa_root_generator,
            &xml_escape(&format!("{}_SARoot", seq[0].event)),
            ROOT_STATE_ID_BASE + seq_state_ids.len() as i32 - 1,
            "null",
        ));
    }

    // FNIS_RootBehavior holds every sequence's SARoot state directly (no
    // "FNISIdles" indirection for sequence-bearing lists), with one global
    // wildcard transition per sequence keyed on its entry (REENTER) event.
    let wildcard_id = ids.alloc();
    let mut transitions = String::new();
    for (event_name, idx) in &root_entry {
        let event_id = event_ids.get(event_name).copied().unwrap_or(-1);
        transitions.push_str(&wildcard_transition(&blend_id, event_id, ROOT_STATE_ID_BASE + *idx as i32, true));
    }
    body.push_str(&transition_array(
        &wildcard_id,
        root_entry.len(),
        &transitions,
    ));

    let states_list = seq_state_ids.join(" ");
    body.push_str(&state_machine(
        &root_sm_id,
        "FNIS_RootBehavior",
        0,
        &states_list,
        seq_state_ids.len(),
        &wildcard_id,
    ));

    let event_count = event_names.len();
    let graph_data_id = ids.alloc();
    let var_values_id = ids.alloc();
    let string_data_id = ids.alloc();
    body.push_str(&variable_value_set(&var_values_id, &variables));
    body.push_str(&string_data(&string_data_id, &event_names, &variables));
    body.push_str(&graph_data(
        &graph_data_id,
        &var_values_id,
        &string_data_id,
        event_count,
        &variables,
    ));
    body.push_str(&behavior_graph(&graph_id, &root_sm_id, &graph_data_id));
    body.push_str(&root_container(&root_id, &graph_id));

    format!(
        r#"<?xml version="1.0" encoding="ascii"?>
<hkpackfile classversion="8" contentsversion="hk_2010.2.0-r1" toplevelobject="{root_id}">

	<hksection name="__data__">

{body}
	</hksection>

</hkpackfile>
"#
    )
}

fn event_prop_array(id: &str, events: &[(i32, Option<String>)]) -> String {
    let mut items = String::new();
    for (eid, payload) in events {
        let p = payload.as_ref().map(|s| s.as_str()).unwrap_or("null");
        items.push_str(&format!(
            r#"
				<hkobject>
					<hkparam name="id">{eid}</hkparam>
					<hkparam name="payload">{p}</hkparam>
				</hkobject>"#
        ));
    }
    format!(
        r#"
		<hkobject name="{id}" class="hkbStateMachineEventPropertyArray" signature="0xb07b4388">
			<hkparam name="events" numelements="{}">{items}
			</hkparam>
		</hkobject>
"#,
        events.len()
    )
}

fn string_payload(id: &str, data: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbStringEventPayload" signature="0xed04256a">
			<hkparam name="data">{data}</hkparam>
		</hkobject>
"#
    )
}

/// `hkbVariableBindingSet` for a `-AV<name>` sequence wrapper: `bindings` is
/// `[(memberPath, variableIndex), ...]`, always `BINDING_TYPE_VARIABLE` with
/// no bit index. `memberClass`/`offsetInObjectPlusOne`/`offsetInArrayPlusOne`/
/// `rootVariableIndex`/`memberType`/`variableType`/`hasOutputBinding` are all
/// `SERIALIZE_IGNORED` in this class and are omitted, same as elsewhere in
/// this file.
fn variable_binding_set(id: &str, bindings: &[(&str, i32)]) -> String {
    let mut items = String::new();
    for (member_path, variable_index) in bindings {
        items.push_str(&format!(
            r#"
				<hkobject>
					<hkparam name="memberPath">{member_path}</hkparam>
					<hkparam name="variableIndex">{variable_index}</hkparam>
					<hkparam name="bitIndex">-1</hkparam>
					<hkparam name="bindingType">BINDING_TYPE_VARIABLE</hkparam>
				</hkobject>"#
        ));
    }
    format!(
        r#"
		<hkobject name="{id}" class="hkbVariableBindingSet" signature="0x338ad4ff">
			<hkparam name="bindings" numelements="{}">{items}
			</hkparam>
			<hkparam name="indexOfBindingToEnable">-1</hkparam>
		</hkobject>
"#,
        bindings.len()
    )
}

/// `BSIsActiveModifier` for a `-AV<name>` sequence wrapper: only
/// `bIsActive0`/`bIsActive1` are bound (via `binding_set`); the other 3
/// slots are present but unused, matching the reference file exactly.
fn is_active_modifier(id: &str, name: &str, binding_set: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="BSIsActiveModifier" signature="0xb0fde45a">
			<hkparam name="variableBindingSet">{binding_set}</hkparam>
			<hkparam name="userData">2</hkparam>
			<hkparam name="name">{name}</hkparam>
			<hkparam name="enable">true</hkparam>
			<hkparam name="bIsActive0">false</hkparam>
			<hkparam name="bInvertActive0">false</hkparam>
			<hkparam name="bIsActive1">false</hkparam>
			<hkparam name="bInvertActive1">false</hkparam>
			<hkparam name="bIsActive2">false</hkparam>
			<hkparam name="bInvertActive2">false</hkparam>
			<hkparam name="bIsActive3">false</hkparam>
			<hkparam name="bInvertActive3">false</hkparam>
			<hkparam name="bIsActive4">false</hkparam>
			<hkparam name="bInvertActive4">false</hkparam>
		</hkobject>
"#
    )
}

/// `hkbModifierGenerator` wrapping a sequence's `_StM` behind a
/// `BSIsActiveModifier` for a `-AV<name>` sequence.
fn modifier_generator(id: &str, name: &str, modifier: &str, generator: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbModifierGenerator" signature="0x1f81fae6">
			<hkparam name="variableBindingSet">null</hkparam>
			<hkparam name="userData">1</hkparam>
			<hkparam name="name">{name}</hkparam>
			<hkparam name="modifier">{modifier}</hkparam>
			<hkparam name="generator">{generator}</hkparam>
		</hkobject>
"#
    )
}

fn empty_clip_trigger_array(id: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbClipTriggerArray" signature="0x59c23a0f">
			<hkparam name="triggers" numelements="0"></hkparam>
		</hkobject>
"#
    )
}

fn clip_generator(id: &str, name: &str, anim_path: &str, triggers: &str, mode: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbClipGenerator" signature="0x333b85b9">
			<hkparam name="variableBindingSet">null</hkparam>
			<hkparam name="userData">0</hkparam>
			<hkparam name="name">{name}</hkparam>
			<hkparam name="animationName">{anim_path}</hkparam>
			<hkparam name="triggers">{triggers}</hkparam>
			<hkparam name="cropStartAmountLocalTime">0.000000</hkparam>
			<hkparam name="cropEndAmountLocalTime">0.000000</hkparam>
			<hkparam name="startTime">0.000000</hkparam>
			<hkparam name="playbackSpeed">1.000000</hkparam>
			<hkparam name="enforcedDuration">0.000000</hkparam>
			<hkparam name="userControlledTimeFraction">0.000000</hkparam>
			<hkparam name="animationBindingIndex">-1</hkparam>
			<hkparam name="mode">{mode}</hkparam>
			<hkparam name="flags">0</hkparam>
		</hkobject>
"#
    )
}

fn state_info(
    id: &str,
    enter: &str,
    exit: &str,
    generator: &str,
    name: &str,
    state_id: i32,
    transitions: &str,
) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbStateMachineStateInfo" signature="0xed7f9d0">
			<hkparam name="variableBindingSet">null</hkparam>
			<hkparam name="listeners" numelements="0"></hkparam>
			<hkparam name="enterNotifyEvents">{enter}</hkparam>
			<hkparam name="exitNotifyEvents">{exit}</hkparam>
			<hkparam name="transitions">{transitions}</hkparam>
			<hkparam name="generator">{generator}</hkparam>
			<hkparam name="name">{name}</hkparam>
			<hkparam name="stateId">{state_id}</hkparam>
			<hkparam name="probability">1.000000</hkparam>
			<hkparam name="enable">true</hkparam>
		</hkobject>
"#
    )
}

fn blend_transition(id: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbBlendingTransitionEffect" signature="0xfd8584fe">
			<hkparam name="variableBindingSet">null</hkparam>
			<hkparam name="userData">0</hkparam>
			<hkparam name="name">FNIS_06sec_BlendTransition</hkparam>
			<hkparam name="selfTransitionMode">SELF_TRANSITION_MODE_CONTINUE_IF_CYCLIC_BLEND_IF_ACYCLIC</hkparam>
			<hkparam name="eventMode">EVENT_MODE_PROCESS_ALL</hkparam>
			<hkparam name="duration">0.600000</hkparam>
			<hkparam name="toGeneratorStartTimeFraction">0.000000</hkparam>
			<hkparam name="flags">FLAG_IGNORE_FROM_WORLD_FROM_MODEL</hkparam>
			<hkparam name="endMode">END_MODE_NONE</hkparam>
			<hkparam name="blendCurve">BLEND_CURVE_SMOOTH</hkparam>
		</hkobject>
"#
    )
}

/// `is_sequence_root`: true for `FNIS_RootBehavior`'s root-level wildcard
/// entering a sequence's `SARoot` state from outside (the
/// `build_sequence_behavior_xml` path); false for the plain, non-sequence
/// `b`-line root wildcard in `build_behavior_xml`.
///
/// The reference sample for the sequence case carries
/// `FLAG_TO_NESTED_STATE_ID_IS_VALID` in addition to the three flags below.
/// NOT VERIFIED: whether `build_behavior_xml`'s `b`-line wildcard also needs
/// this flag - no pure-`b`-line reference file was available to check (the
/// AnimList used for this investigation has no `b`-only lines), so the
/// `b`-line call site is left unchanged (`is_sequence_root = false`) rather
/// than guessed at. If a `b`-only reference ever turns up, check it before
/// assuming either branch is right.
fn wildcard_transition(blend_id: &str, event_id: i32, to_state: i32, is_sequence_root: bool) -> String {
    let flags = if is_sequence_root {
        "FLAG_TO_NESTED_STATE_ID_IS_VALID|FLAG_IS_LOCAL_WILDCARD|FLAG_IS_GLOBAL_WILDCARD|FLAG_DISABLE_CONDITION"
    } else {
        "FLAG_DISABLE_CONDITION|FLAG_IS_GLOBAL_WILDCARD|FLAG_IS_LOCAL_WILDCARD"
    };
    format!(
        r#"
				<hkobject>
					<hkparam name="triggerInterval">
						<hkobject>
							<hkparam name="enterEventId">-1</hkparam>
							<hkparam name="exitEventId">-1</hkparam>
							<hkparam name="enterTime">0.000000</hkparam>
							<hkparam name="exitTime">0.000000</hkparam>
						</hkobject>
					</hkparam>
					<hkparam name="initiateInterval">
						<hkobject>
							<hkparam name="enterEventId">-1</hkparam>
							<hkparam name="exitEventId">-1</hkparam>
							<hkparam name="enterTime">0.000000</hkparam>
							<hkparam name="exitTime">0.000000</hkparam>
						</hkobject>
					</hkparam>
					<hkparam name="transition">{blend_id}</hkparam>
					<hkparam name="condition">null</hkparam>
					<hkparam name="eventId">{event_id}</hkparam>
					<hkparam name="toStateId">{to_state}</hkparam>
					<hkparam name="fromNestedStateId">0</hkparam>
					<hkparam name="toNestedStateId">0</hkparam>
					<hkparam name="priority">0</hkparam>
					<hkparam name="flags">{flags}</hkparam>
				</hkobject>"#
    )
}

/// Local-wildcard transition for sequence stage advancement: one entry per
/// stage inside a sequence, all stored in a single array shared by reference
/// across every state in that sequence (not chained per-state). Fires while
/// any state *in this state machine* is active (`FLAG_IS_LOCAL_WILDCARD`),
/// unlike [`wildcard_transition`] which also carries `FLAG_IS_GLOBAL_WILDCARD`
/// for entry from outside the owning state machine.
fn local_wildcard_transition(blend_id: &str, event_id: i32, to_state: i32) -> String {
    format!(
        r#"
				<hkobject>
					<hkparam name="triggerInterval">
						<hkobject>
							<hkparam name="enterEventId">-1</hkparam>
							<hkparam name="exitEventId">-1</hkparam>
							<hkparam name="enterTime">0.000000</hkparam>
							<hkparam name="exitTime">0.000000</hkparam>
						</hkobject>
					</hkparam>
					<hkparam name="initiateInterval">
						<hkobject>
							<hkparam name="enterEventId">-1</hkparam>
							<hkparam name="exitEventId">-1</hkparam>
							<hkparam name="enterTime">0.000000</hkparam>
							<hkparam name="exitTime">0.000000</hkparam>
						</hkobject>
					</hkparam>
					<hkparam name="transition">{blend_id}</hkparam>
					<hkparam name="condition">null</hkparam>
					<hkparam name="eventId">{event_id}</hkparam>
					<hkparam name="toStateId">{to_state}</hkparam>
					<hkparam name="fromNestedStateId">0</hkparam>
					<hkparam name="toNestedStateId">0</hkparam>
					<hkparam name="priority">0</hkparam>
					<hkparam name="flags">FLAG_IS_LOCAL_WILDCARD|FLAG_DISABLE_CONDITION</hkparam>
				</hkobject>"#
    )
}

fn transition_array(id: &str, count: usize, items: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbStateMachineTransitionInfoArray" signature="0xe397b11e">
			<hkparam name="transitions" numelements="{count}">{items}
			</hkparam>
		</hkobject>
"#
    )
}

fn state_machine(
    id: &str,
    name: &str,
    start_state_id: i32,
    states: &str,
    state_count: usize,
    wildcard: &str,
) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbStateMachine" signature="0x816c1dcb">
			<hkparam name="variableBindingSet">null</hkparam>
			<hkparam name="userData">0</hkparam>
			<hkparam name="name">{name}</hkparam>
			<hkparam name="eventToSendWhenStateOrTransitionChanges">
				<hkobject>
					<hkparam name="id">-1</hkparam>
					<hkparam name="payload">null</hkparam>
				</hkobject>
			</hkparam>
			<hkparam name="startStateChooser">null</hkparam>
			<hkparam name="startStateId">{start_state_id}</hkparam>
			<hkparam name="returnToPreviousStateEventId">-1</hkparam>
			<hkparam name="randomTransitionEventId">-1</hkparam>
			<hkparam name="transitionToNextHigherStateEventId">-1</hkparam>
			<hkparam name="transitionToNextLowerStateEventId">-1</hkparam>
			<hkparam name="syncVariableIndex">-1</hkparam>
			<hkparam name="wrapAroundStateId">false</hkparam>
			<hkparam name="maxSimultaneousTransitions">32</hkparam>
			<hkparam name="startStateMode">START_STATE_MODE_DEFAULT</hkparam>
			<hkparam name="selfTransitionMode">SELF_TRANSITION_MODE_NO_TRANSITION</hkparam>
			<hkparam name="states" numelements="{state_count}">
				{states}
			</hkparam>
			<hkparam name="wildcardTransitions">{wildcard}</hkparam>
		</hkobject>
"#
    )
}

/// `variables`: `(name, VARIABLE_TYPE_*)` pairs, in index order. The fixed
/// base case is `[("bAnimationDriven", "VARIABLE_TYPE_BOOL"), ("IsFNIS",
/// "VARIABLE_TYPE_INT32")]`; a `-AV<name>` sequence appends one
/// `VARIABLE_TYPE_BOOL` entry per distinct name.
fn variable_value_set(id: &str, variables: &[(String, &str)]) -> String {
    let values: String = variables
        .iter()
        .map(|_| {
            "\n\t\t\t\t<hkobject>\n\t\t\t\t\t<hkparam name=\"value\">0</hkparam>\n\t\t\t\t</hkobject>"
                .to_string()
        })
        .collect();
    format!(
        r#"
		<hkobject name="{id}" class="hkbVariableValueSet" signature="0x27812d8d">
			<hkparam name="wordVariableValues" numelements="{}">{values}
			</hkparam>
			<hkparam name="quadVariableValues" numelements="0"></hkparam>
			<hkparam name="variantVariableValues" numelements="0"></hkparam>
		</hkobject>
"#,
        variables.len()
    )
}

fn string_data(id: &str, event_names: &[String], variables: &[(String, &str)]) -> String {
    let events: String = event_names
        .iter()
        .map(|e| format!("\n\t\t\t\t<hkcstring>{}</hkcstring>", xml_escape(e)))
        .collect();
    let var_names: String = variables
        .iter()
        .map(|(name, _)| format!("\n\t\t\t\t<hkcstring>{}</hkcstring>", xml_escape(name)))
        .collect();
    format!(
        r#"
		<hkobject name="{id}" class="hkbBehaviorGraphStringData" signature="0xc713064e">
			<hkparam name="eventNames" numelements="{}">{events}
			</hkparam>
			<hkparam name="attributeNames" numelements="1">
				<hkcstring>AttrWM</hkcstring>
			</hkparam>
			<hkparam name="variableNames" numelements="{}">{var_names}
			</hkparam>
			<hkparam name="characterPropertyNames" numelements="0"></hkparam>
		</hkobject>
"#,
        event_names.len(),
        variables.len()
    )
}

fn graph_data(
    id: &str,
    var_values: &str,
    string_data: &str,
    event_count: usize,
    variables: &[(String, &str)],
) -> String {
    let mut event_infos = String::new();
    for _ in 0..event_count {
        event_infos.push_str(
            r#"
				<hkobject>
					<hkparam name="flags">0</hkparam>
				</hkobject>"#,
        );
    }
    let mut variable_infos = String::new();
    for (_, ty) in variables {
        variable_infos.push_str(&format!(
            r#"
				<hkobject>
					<hkparam name="role">
						<hkobject>
							<hkparam name="role">ROLE_DEFAULT</hkparam>
							<hkparam name="flags">0</hkparam>
						</hkobject>
					</hkparam>
					<hkparam name="type">{ty}</hkparam>
				</hkobject>"#
        ));
    }
    format!(
        r#"
		<hkobject name="{id}" class="hkbBehaviorGraphData" signature="0x95aca5d">
			<hkparam name="attributeDefaults" numelements="1">
				0.000000
			</hkparam>
			<hkparam name="variableInfos" numelements="{}">{variable_infos}
			</hkparam>
			<hkparam name="characterPropertyInfos" numelements="0"></hkparam>
			<hkparam name="eventInfos" numelements="{event_count}">{event_infos}
			</hkparam>
			<hkparam name="wordMinVariableValues" numelements="0"></hkparam>
			<hkparam name="wordMaxVariableValues" numelements="0"></hkparam>
			<hkparam name="variableInitialValues">{var_values}</hkparam>
			<hkparam name="stringData">{string_data}</hkparam>
		</hkobject>
"#,
        variables.len()
    )
}

fn behavior_graph(id: &str, root_gen: &str, data: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkbBehaviorGraph" signature="0xb1218f86">
			<hkparam name="variableBindingSet">null</hkparam>
			<hkparam name="userData">0</hkparam>
			<hkparam name="name">FNISBehavior.hkb</hkparam>
			<hkparam name="variableMode">VARIABLE_MODE_DISCARD_WHEN_INACTIVE</hkparam>
			<hkparam name="rootGenerator">{root_gen}</hkparam>
			<hkparam name="data">{data}</hkparam>
		</hkobject>
"#
    )
}

fn root_container(id: &str, graph: &str) -> String {
    format!(
        r#"
		<hkobject name="{id}" class="hkRootLevelContainer" signature="0x2772c11e">
			<hkparam name="namedVariants" numelements="1">
				<hkobject>
					<hkparam name="name">hkbBehaviorGraph</hkparam>
					<hkparam name="className">hkbBehaviorGraph</hkparam>
					<hkparam name="variant">{graph}</hkparam>
				</hkobject>
			</hkparam>
		</hkobject>
"#
    )
}
