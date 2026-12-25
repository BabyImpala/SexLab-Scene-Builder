use super::*;

#[test]
fn keeps_duplicates_and_skips_malformed() {
    let dir = std::env::temp_dir().join(format!("slsb_ostim_parse_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("x")).unwrap();
    let files = [
        dir.join("Node.json"),
        dir.join("x/node.json"),
        dir.join("bad.json"),
    ];
    std::fs::write(&files[0], "\u{feff}{}").unwrap();
    std::fs::write(&files[1], r#"{"modPack":"a"}"#).unwrap();
    std::fs::write(&files[2], "{").unwrap();
    let roots = [SceneRoot {
        option: PathBuf::new(),
        dir: dir.clone(),
        files: files.to_vec(),
    }];

    let mut warnings = Vec::new();
    let nodes = parse_nodes(&roots, &mut warnings);

    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].rel, "Node.json");
    assert_eq!(nodes[1].rel, "x/node.json");
    assert_eq!(warnings.len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}
