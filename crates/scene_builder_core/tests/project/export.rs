use std::fs;
use std::path::PathBuf;

use scene_builder_core::definitions::NanoID;
use scene_builder_core::project::io::export::{ExportOptions, dir_nonempty, move_dir_contents};
use scene_builder_core::project::package::Package;

#[test]
fn fnis_mod_name_matches_pack_name_for_convert_workflow() {
    let mut pack = Package::new();
    pack.pack_name = "BPAnims".into();
    pack.pack_author = "Unknown".into();
    // Author must not change the FNIS folder — overlays expect animations/BPAnims/
    assert_eq!(pack.fnis_mod_name(), "BPAnims");
    assert_eq!(pack.slr_file_stem(), "BPAnims");

    pack.pack_name = "Billyy_Human".into();
    pack.pack_author = "Billyy".into();
    assert_eq!(pack.fnis_mod_name(), "Billyy_Human");

    pack.pack_name.clear();
    pack.prefix_hash = NanoID("yhd9".into());
    assert_eq!(pack.fnis_mod_name(), "yhd9");
}

#[test]
fn move_dir_contents_overwrites_and_keeps_extras() {
    let tmp = std::env::temp_dir().join(format!("slsb_move_{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
    let src = tmp.join("src");
    let dst = tmp.join("dst");
    fs::create_dir_all(src.join("a")).unwrap();
    fs::create_dir_all(dst.join("a")).unwrap();
    fs::write(src.join("a/file.txt"), b"new").unwrap();
    fs::write(dst.join("a/file.txt"), b"old").unwrap();
    fs::write(dst.join("a/clip.hkx"), b"keep").unwrap();
    move_dir_contents(&src, &dst).unwrap();
    assert_eq!(fs::read(dst.join("a/file.txt")).unwrap(), b"new");
    assert_eq!(fs::read(dst.join("a/clip.hkx")).unwrap(), b"keep");
    assert!(dir_nonempty(&dst));
    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn billy_human_build_writes_detectable_layout() {
    // Local-machine corpus: pass the Billyy_Human `.slsb.json` path via env var.
    let src = match std::env::var("SLSB_BILLY_HUMAN_SRC") {
        Ok(p) => PathBuf::from(p),
        Err(_) => {
            eprintln!("skip: set SLSB_BILLY_HUMAN_SRC to run the Billyy_Human build test");
            return;
        }
    };
    if !src.is_file() {
        panic!("SLSB_BILLY_HUMAN_SRC is not a file: {}", src.display());
    }
    let file = fs::File::open(&src).unwrap();
    let project = Package::from_file(file).unwrap();
    let out = std::env::temp_dir().join(format!("slsb_billy_build_{}", std::process::id()));
    let _ = fs::remove_dir_all(&out);
    project.build(out.clone(), &ExportOptions::default()).unwrap();

    let list = out
        .join("meshes")
        .join("actors")
        .join("character")
        .join("animations")
        .join("Billyy_Human")
        .join("FNIS_Billyy_Human_List.txt");
    let behavior = out
        .join("meshes")
        .join("actors")
        .join("character")
        .join("behaviors")
        .join("FNIS_Billyy_Human_Behavior.hkx");
    let slr = out
        .join("SKSE")
        .join("SexLab")
        .join("Registry")
        .join("Billyy_Human.slr");
    assert!(list.is_file(), "missing AnimList {}", list.display());
    assert!(
        behavior.is_file(),
        "missing Behavior {}",
        behavior.display()
    );
    assert!(slr.is_file(), "missing registry {}", slr.display());
    let list_bytes = fs::read(&list).unwrap();
    assert!(list_bytes.windows(2).any(|w| w == b"\r\n"));
    // Behavior gen only succeeds when AnimList path matches Pandora layout.
    assert!(
        scene_builder_core::behavior_gen::behavior_path_for_list(&list).is_some(),
        "AnimList path not recognized as FNIS layout: {}",
        list.display()
    );

    let _ = fs::remove_dir_all(&out);
}
