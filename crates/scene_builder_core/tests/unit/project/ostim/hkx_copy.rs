use super::*;

#[test]
fn copies_renamed_and_reports_missing() {
    let root = std::env::temp_dir().join(format!("slsb_ostim_hkx_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let source = root.join("source");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("Anim_A1_S1.hkx"), b"clip").unwrap();
    let index = HkxIndex::new();
    index.add_dir_blocking(&source, true);

    let copies = [
        HkxCopy {
            sources: vec!["Anim_A1_S1".into()],
            target: "Anim_0".into(),
        },
        HkxCopy {
            sources: vec!["Anim_A2_S1".into()],
            target: "Anim_1".into(),
        },
    ];
    let report = copy_hkx(&index, &root.join("out"), &copies).unwrap();

    assert_eq!(report.copied, 1);
    assert_eq!(report.missing, ["Anim_1"]);
    assert_eq!(std::fs::read(root.join("out/Anim_0.hkx")).unwrap(), b"clip");
    let _ = std::fs::remove_dir_all(&root);
}
