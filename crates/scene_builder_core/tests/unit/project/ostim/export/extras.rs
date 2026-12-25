use std::fs;

use super::*;

#[test]
fn only_animation_hkx_files_are_copied() {
    let base = std::env::temp_dir().join(format!("slsb_ostim_clips_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let (source, pack, staging) = (base.join("src"), base.join("pack"), base.join("staging"));
    let dir = "meshes/actors/character/animations/Pack";
    fs::create_dir_all(source.join(dir)).unwrap();
    fs::write(source.join(dir).join("a_0.hkx"), "x").unwrap();
    fs::write(source.join(dir).join("notes.txt"), "x").unwrap();
    fs::write(source.join("Pack.esp"), "x").unwrap();

    copy_pack_clips(&source, &pack, &staging, &HashSet::new()).unwrap();

    assert!(staging.join(dir).join("a_0.hkx").exists());
    assert!(!staging.join(dir).join("notes.txt").exists());
    assert!(!staging.join("Pack.esp").exists());
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn icons_are_read_from_the_source() {
    let base = std::env::temp_dir().join(format!("slsb_ostim_assets_{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let source = base.join("src");
    fs::create_dir_all(source.join("Interface/OStim/icons/Pack")).unwrap();
    fs::write(source.join("Interface/OStim/icons/Pack/kiss.dds"), "x").unwrap();

    assert_eq!(pack_icons(&source), ["Pack/kiss"]);
    let _ = fs::remove_dir_all(&base);
}
