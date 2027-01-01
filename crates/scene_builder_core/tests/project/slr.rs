use std::fs;

use scene_builder_core::definitions::NanoID;
use scene_builder_core::project::io::export::ExportOptions;
use scene_builder_core::project::package::Package;

use super::two_stage_scene;

#[test]
fn slr_uses_pack_name_and_optional_version() {
    let mut pack = Package::new();
    pack.pack_name = "BPAnims".into();
    pack.pack_author = "3jiou".into();
    assert_eq!(pack.fnis_mod_name(), "BPAnims");
    assert_eq!(pack.slr_file_stem(), "BPAnims");

    pack.pack_version = "1.2.3".into();
    assert_eq!(pack.fnis_mod_name(), "BPAnims");
    assert_eq!(pack.slr_file_stem(), "BPAnims_1.2.3");

    let out = std::env::temp_dir().join(format!("slsb_pack_paths_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    fs::create_dir_all(&out).unwrap();
    pack.build(out.clone(), &ExportOptions::default()).unwrap();
    let slr = out
        .join("SKSE")
        .join("SexLab")
        .join("Registry")
        .join("BPAnims_1.2.3.slr");
    assert!(slr.is_file(), "missing {}", slr.display());
    pack.write_slal_json(&out).unwrap();
    let slal = out.join("SLAnims").join("json").join("BPAnims.json");
    assert!(slal.is_file(), "missing {}", slal.display());
    let _ = fs::remove_dir_all(&out);
}

#[test]
fn slr_binary_merges_scene_tags_into_stages_and_writes_filtered_scene_count() {
    use scene_builder_core::definitions::Node;
    use scene_builder_core::project::slr::encode_binary::EncodeBinary;

    let mut pack = Package::new();
    pack.pack_name = "Anubs Invis".into();
    pack.pack_author = "Anub".into();

    let mut good = two_stage_scene("sc123456", "Invis Table", "Ev_A1_S1", "Ev_A1_S2");
    good.id = NanoID("sc123456".into());
    good.stages[0].id = NanoID("st000001".into());
    good.stages[1].id = NanoID("st000002".into());
    good.root = good.stages[0].id.clone();
    good.graph.clear();
    good.graph.insert(
        good.stages[0].id.clone(),
        Node {
            dest: vec![good.stages[1].id.clone()],
            ..Node::default()
        },
    );
    good.graph.insert(good.stages[1].id.clone(), Node::default());
    good.tags = vec!["Anubs".into(), "Vaginal".into(), "Invis Furn".into()];
    // Stage 0 has no stage-only tags (matches fresh SLAL import); stage 1 adds one + a dup.
    good.stages[0].tags.clear();
    good.stages[1].tags = vec!["vaginal".into(), "Climax".into()];
    pack.scenes.insert(good.id.clone(), good);

    // Skipped scene (has_warnings = true) must not inflate the binary scene count.
    let mut skipped = two_stage_scene("sc999999", "Broken", "Bad_1", "Bad_2");
    skipped.id = NanoID("sc999999".into());
    skipped.has_warnings = true;
    pack.scenes.insert(skipped.id.clone(), skipped);

    let mut buf = Vec::new();
    pack.write_byte(&mut buf);

    // Parse the .slr v4 binary header & single scene to EOF.
    let mut cur = 0usize;
    let read_u8 = |cur: &mut usize| -> u8 {
        let v = buf[*cur];
        *cur += 1;
        v
    };
    let read_u64 = |cur: &mut usize| -> u64 {
        let v = u64::from_be_bytes(buf[*cur..*cur + 8].try_into().unwrap());
        *cur += 8;
        v
    };
    let read_str = |cur: &mut usize| -> String {
        let len = read_u64(cur) as usize;
        let s = String::from_utf8(buf[*cur..*cur + len].to_vec()).unwrap();
        *cur += len;
        s
    };
    let read_nanoid = |cur: &mut usize, len: usize| -> String {
        let s = String::from_utf8(buf[*cur..*cur + len].to_vec()).unwrap();
        *cur += len;
        s
    };

    assert_eq!(read_u8(&mut cur), 4);
    assert_eq!(read_str(&mut cur), "Anubs Invis");
    assert_eq!(read_str(&mut cur), "Anub");
    assert_eq!(read_nanoid(&mut cur, 4), pack.prefix_hash.0);
    assert_eq!(read_u64(&mut cur), 1, "must write filtered scene count");

    // Scene header
    assert_eq!(read_nanoid(&mut cur, 8), "sc123456");
    assert_eq!(read_str(&mut cur), "Invis Table");
    let pos_count = read_u64(&mut cur);
    assert_eq!(pos_count, 1);
    cur += 1 + 1 + 4 + 1; // race, sex, scale, flags

    // Stages
    let stage_count = read_u64(&mut cur);
    assert_eq!(stage_count, 2);
    let mut stage_tags = Vec::new();
    for _ in 0..stage_count {
        let _stage_id = read_nanoid(&mut cur, 8);
        let stage_pos_count = read_u64(&mut cur);
        for _ in 0..stage_pos_count {
            let _event = read_str(&mut cur);
            cur += 1 + 16 + 1; // climax, offset (4x i32), strip_data
            let ptag_count = read_u64(&mut cur);
            for _ in 0..ptag_count {
                let _ = read_str(&mut cur);
            }
        }
        cur += 4; // fixed_len
        let _nav = read_str(&mut cur);
        let tag_count = read_u64(&mut cur);
        let mut tags = Vec::new();
        for _ in 0..tag_count {
            tags.push(read_str(&mut cur));
        }
        stage_tags.push(tags);
    }

    assert_eq!(stage_tags[0], vec!["anubs", "vaginal", "invisfurn"]);
    assert_eq!(
        stage_tags[1],
        vec!["anubs", "vaginal", "invisfurn", "climax"]
    );

    // Graph
    let graph_count = read_u64(&mut cur);
    assert_eq!(graph_count, 2);
    for _ in 0..graph_count {
        let _k = read_nanoid(&mut cur, 8);
        let dest_count = read_u64(&mut cur);
        for _ in 0..dest_count {
            let _d = read_nanoid(&mut cur, 8);
        }
    }
    // Furniture (u32 flags + bool allow_bed + 4x i32 offset) + bool private
    cur += 4 + 1 + 16 + 1;
    assert_eq!(cur, buf.len(), "should consume entire .slr buffer cleanly");
}
