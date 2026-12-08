use super::*;
use crate::behavior_gen::animlist::AnimLine;
use crate::behavior_gen::hkx_pack::{xml_to_hkx_bytes, HkxPackError};
use havok_classes::Classes;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

fn object_id_sequence(xml: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in xml.lines() {
        let t = line.trim_start();
        if let Some(rest) = t.strip_prefix("<hkobject name=\"") {
            let (id, rest) = rest.split_once('"').unwrap();
            if let Some(idx) = rest.find("class=\"") {
                let rest = &rest[idx + 7..];
                let (cls, _) = rest.split_once('"').unwrap();
                out.push((id.to_string(), cls.to_string()));
            }
        }
    }
    out
}

fn assert_pack_matches_fixture(pack: &str, race: &str, list_name: &str, hkx_name: &str) {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/behavior_samples");
    let list = samples.join(list_name);
    let reference = samples.join(hkx_name);
    assert!(list.is_file(), "missing fixture list {}", list.display());
    assert!(
        reference.is_file(),
        "missing fixture hkx {}",
        reference.display()
    );

    let tmp = std::env::temp_dir().join(format!("slsb-beh-unit-{}", {
        let mut h = DefaultHasher::new();
        (pack, list_name).hash(&mut h);
        std::time::SystemTime::now().hash(&mut h);
        h.finish()
    }));
    let _ = fs::remove_dir_all(&tmp);
    let pack_dir = tmp
        .join("meshes")
        .join("actors")
        .join(race)
        .join("animations")
        .join(pack);
    fs::create_dir_all(&pack_dir).unwrap();
    let list_path = pack_dir.join(format!("FNIS_{pack}_List.txt"));
    fs::copy(&list, &list_path).unwrap();
    let out = tmp.join(format!("{pack}_Behavior.hkx"));
    std::env::set_var("SLSB_KEEP_BEHAVIOR_XML", "1");
    generate_behavior_to(&list_path, &out).unwrap_or_else(|e| {
        panic!("generate failed for {pack}: {e}");
    });
    let gen_bytes = fs::read(&out).unwrap();
    let ref_bytes = fs::read(&reference).unwrap();
    if gen_bytes != ref_bytes {
        let xml_path = out.with_extension("xml");
        panic!(
            "{pack}: generated HKX differs from reference\n  gen={} ({} bytes)\n  ref={} ({} bytes)\n  gen_xml={}",
            out.display(),
            gen_bytes.len(),
            reference.display(),
            ref_bytes.len(),
            xml_path.display()
        );
    }
}

#[test]
#[ignore = "requires local research/behavior_samples (not in repo)"]
fn chaurus_matches_reference_hkx() {
    assert_pack_matches_fixture(
        "Billyy_CreatureFurniture",
        "chaurus",
        "pplus_chaurus_List.txt",
        "pplus_chaurus_Behavior.hkx",
    );
}

#[test]
#[ignore = "requires local research/behavior_samples (not in repo)"]
fn lesbiandd_matches_reference_hkx() {
    assert_pack_matches_fixture(
        "Billyy_HumanLesbianDD",
        "character",
        "pplus_lesbiandd_List.txt",
        "pplus_lesbiandd_Behavior.hkx",
    );
}

#[test]
fn billy_slp_corpus_byte_identical() {
    let corpus = match std::env::var("SLSB_BEHAVIOR_CORPUS") {
        Ok(p) => PathBuf::from(p),
        Err(_) => {
            eprintln!("skip: set SLSB_BEHAVIOR_CORPUS to run full corpus smoke");
            return;
        }
    };
    if !corpus.is_dir() {
        panic!(
            "SLSB_BEHAVIOR_CORPUS is not a directory: {}",
            corpus.display()
        );
    }

    let tmp = std::env::temp_dir().join(format!("slsb-beh-corpus-{}", {
        let mut h = DefaultHasher::new();
        std::time::SystemTime::now().hash(&mut h);
        h.finish()
    }));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let mut pairs: Vec<(PathBuf, PathBuf)> = Vec::new();
    visit_lists(&corpus, &mut |list| {
        if behavior_path_for_list(list).is_none() {
            return;
        }
        let text = match fs::read_to_string(list) {
            Ok(t) => t,
            Err(_) => return,
        };
        let Ok(lines) = parse_animlist(&text) else {
            return;
        };
        if lines.is_empty() || lines.iter().any(|l| l.anim_type != "b") {
            return;
        }
        let Some(ref_hkx) = behavior_path_for_list(list) else {
            return;
        };
        // Reference must exist next to the corpus list (same relative actors layout).
        if !ref_hkx.is_file() {
            return;
        }
        pairs.push((list.to_path_buf(), ref_hkx));
    })
    .unwrap();

    assert!(
        !pairs.is_empty(),
        "no P+ b-line list/behavior pairs under {}",
        corpus.display()
    );

    let mut failed = Vec::new();
    let mut ok = 0usize;
    for (i, (list, reference)) in pairs.iter().enumerate() {
        let rel = list.strip_prefix(&corpus).unwrap_or(list);
        let work_list = {
            // Preserve path from meshes/ so race_path_from_list works.
            let parts: Vec<_> = list.iter().filter_map(|c| c.to_str()).collect();
            let Some(mi) = parts.iter().position(|p| p.eq_ignore_ascii_case("meshes")) else {
                failed.push(format!("{}: no meshes/ in path", rel.display()));
                continue;
            };
            let dest = tmp.join(format!("case_{i}")).join(PathBuf::from_iter(
                parts[mi..].iter().map(|s| s.to_string()),
            ));
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::copy(list, &dest).unwrap();
            dest
        };
        let gen = match generate_behavior_for_list(&work_list) {
            Ok(p) => p,
            Err(e) => {
                failed.push(format!("{}: generate error: {e}", rel.display()));
                continue;
            }
        };
        let gen_bytes = fs::read(&gen).unwrap();
        let ref_bytes = fs::read(reference).unwrap();
        if gen_bytes == ref_bytes {
            ok += 1;
            println!("[OK] {}", rel.display());
        } else {
            failed.push(format!(
                "{}: byte mismatch gen={}B ref={}B",
                rel.display(),
                gen_bytes.len(),
                ref_bytes.len()
            ));
            println!("[FAIL] {}", rel.display());
        }
    }

    println!(
        "Passed {}/{}  failed {}",
        ok,
        ok + failed.len(),
        failed.len()
    );
    if !failed.is_empty() {
        panic!("corpus failures:\n{}", failed.join("\n"));
    }
}

#[test]
fn anpack_user_list_regenerates_byte_identical_behavior() {
    let research = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research");
    let list_src = research.join("FNIS_AnPack_List.txt");
    let ref_hkx = research.join("FNIS_AnPack_Behavior.hkx");
    if !list_src.is_file() || !ref_hkx.is_file() {
        eprintln!("skip: research/FNIS_AnPack_* missing");
        return;
    }

    let tmp = std::env::temp_dir().join(format!("slsb_anpack_smoke_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let pack_dir = tmp
        .join("meshes")
        .join("actors")
        .join("character")
        .join("animations")
        .join("AnPack");
    fs::create_dir_all(&pack_dir).unwrap();
    let list_path = pack_dir.join("FNIS_AnPack_List.txt");
    fs::copy(&list_src, &list_path).unwrap();

    let out = generate_behavior_for_list(&list_path).expect("generate AnPack behavior");
    let gen = fs::read(&out).unwrap();
    let reference = fs::read(&ref_hkx).unwrap();
    assert_eq!(
        gen,
        reference,
        "AnPack Behavior must be byte-identical to user/reference output (gen={}B ref={}B)",
        gen.len(),
        reference.len()
    );
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
#[ignore = "requires local research/behavior_samples (not in repo)"]
fn lesbiandd_xml_object_order_matches_reference() {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/behavior_samples");
    let list = samples.join("pplus_lesbiandd_List.txt");
    let ref_xml = samples.join("pplus_lesbiandd_Behavior.xml");
    let text = fs::read_to_string(&list).unwrap();
    let lines = parse_animlist(&text).unwrap();
    let fixed = fixed_events_for_race("character");
    let gen = build_behavior_xml("Billyy_HumanLesbianDD", &lines, &fixed);
    let ref_text = fs::read_to_string(&ref_xml).unwrap();
    let gen_seq = object_id_sequence(&gen);
    let ref_seq = object_id_sequence(&ref_text);
    let mism = gen_seq
        .iter()
        .zip(ref_seq.iter())
        .enumerate()
        .filter(|(_, (g, r))| g != r)
        .take(10)
        .collect::<Vec<_>>();
    assert_eq!(
        gen_seq.len(),
        ref_seq.len(),
        "object count gen={} ref={}",
        gen_seq.len(),
        ref_seq.len()
    );
    assert!(mism.is_empty(), "first object-order mismatches: {:?}", mism);
}

const INLINE_LIST: &str = "Version V1.0\n\
b -md ev_a_s1 anim_a_s1.hkx\n\
b -a,Tn ev_b_s1 anim_b_s1.hkx\n\
b -md ev_c_s2 anim_c_s2.hkx\n";

fn inline_xml() -> (String, Vec<AnimLine>) {
    let lines = parse_animlist(INLINE_LIST).unwrap();
    let fixed = fixed_events_for_race("character");
    (build_behavior_xml("TestPack", &lines, &fixed), lines)
}

/// Template/pointer mistakes fail here instead of at pack time (or silently).
#[test]
fn generated_xml_parses_and_graph_validates() {
    let (xml, _) = inline_xml();
    // Packing parses the XML and runs the checked sort, so it validates the graph.
    let bytes = xml_to_hkx_bytes(&xml).unwrap_or_else(|e| panic!("{e}"));
    assert!(!bytes.is_empty());
}

/// Assert on typed classes rather than string-matching the XML.
#[test]
fn generated_graph_has_expected_clips_and_state_machines() {
    let (xml, lines) = inline_xml();
    let classes: serde_hkx_features::ClassMap = serde_hkx::from_str(&xml).expect("parse");

    let clip_paths: Vec<String> = classes
        .values()
        .filter_map(|c| match c {
            Classes::hkbClipGenerator(g) => Some(g.m_animationName.to_string()),
            _ => None,
        })
        .collect();
    for l in &lines {
        let want = format!(r"Animations\TestPack\{}", l.file);
        assert!(
            clip_paths.iter().any(|p| p == &want),
            "no hkbClipGenerator for {want}; have {clip_paths:?}"
        );
    }

    assert!(
        classes
            .values()
            .any(|c| matches!(c, Classes::hkbStateMachine(_))),
        "no hkbStateMachine"
    );
    assert!(
        classes
            .values()
            .any(|c| matches!(c, Classes::hkbStateMachineStateInfo(_))),
        "no hkbStateMachineStateInfo"
    );
}

/// Pack in memory, parse the bytes back, expect the same class count; packing
/// must be deterministic.
#[test]
fn packed_hkx_round_trips() {
    let (xml, _) = inline_xml();
    let expected = serde_hkx::from_str::<serde_hkx_features::ClassMap>(&xml)
        .expect("parse xml")
        .len();
    let bytes = xml_to_hkx_bytes(&xml).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(&bytes[4..8], &[0x10, 0xC0, 0xC0, 0x10], "HKX magic");
    let back: serde_hkx_features::ClassMap = serde_hkx::from_bytes(&bytes).expect("reparse hkx");
    assert_eq!(back.len(), expected);
    assert_eq!(bytes, xml_to_hkx_bytes(&xml).unwrap());
}

#[test]
fn dangling_pointer_is_rejected() {
    let (xml, _) = inline_xml();
    // Point the first hkbClipGenerator's triggers at an object that does not exist.
    let broken = xml.replacen(
        "<hkparam name=\"triggers\">#",
        "<hkparam name=\"triggers\">#9999",
        1,
    );
    assert!(matches!(
        xml_to_hkx_bytes(&broken),
        Err(HkxPackError::Parse(_) | HkxPackError::GraphInvalid(_))
    ));
}

/// Readable line diff against a reference FNIS XML (skips when the sample is absent).
#[test]
fn lesbiandd_xml_diff_against_reference() {
    let samples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../research/behavior_samples");
    let (Ok(list), Ok(ref_xml)) = (
        fs::read_to_string(samples.join("pplus_lesbiandd_List.txt")),
        fs::read_to_string(samples.join("pplus_lesbiandd_Behavior.xml")),
    ) else {
        eprintln!("skip: research/behavior_samples missing");
        return;
    };
    let lines = parse_animlist(&list).unwrap();
    let gen = build_behavior_xml(
        "Billyy_HumanLesbianDD",
        &lines,
        &fixed_events_for_race("character"),
    );
    let d = serde_hkx_features::diff::diff(&ref_xml, &gen, false);
    let changed: Vec<&str> = d
        .lines()
        .filter(|l| l.starts_with('+') || l.starts_with('-'))
        .take(40)
        .collect();
    assert!(
        changed.is_empty(),
        "XML differs from reference:\n{}",
        changed.join("\n")
    );
}
