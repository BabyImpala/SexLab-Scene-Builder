use super::*;

#[test]
fn pack_sets_are_listed_with_the_installed_ones() {
    let source = std::env::temp_dir().join(format!("slsb_ostim_expr_{}", std::process::id()));
    let _ = fs::remove_dir_all(&source);
    let folder = source.join("SKSE/Plugins/OStim/facial expressions");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.json"), "{\"sets\": [\"Confused-1\"]}").unwrap();
    fs::write(folder.join("b.json"), "{\"actionActors\": [\"kissing\"]}").unwrap();

    let mut package = Package::default();
    let path = source.to_string_lossy().into_owned();
    package.ostim.insert("source".into(), path.into());

    assert_eq!(
        expression_sets(&package, &["Default".into()]),
        ["confused-1", "default"]
    );
    let _ = fs::remove_dir_all(&source);
}
