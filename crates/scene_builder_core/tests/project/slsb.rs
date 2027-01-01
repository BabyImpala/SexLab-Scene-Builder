use scene_builder_core::project::package::Package;

#[test]
fn pack_version_round_trips_in_project_json_only() {
    let mut pack = Package::new();
    pack.pack_name = "AnPack".into();
    pack.pack_author = "Author".into();
    pack.pack_version = "1.2.3".into();
    let json = serde_json::to_string(&pack).unwrap();
    assert!(json.contains("\"pack_version\":\"1.2.3\""));
    let loaded: Package = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded.pack_version, "1.2.3");
    let legacy = r#"{
            "version": 4,
            "pack_name": "AnPack",
            "pack_author": "Author",
            "prefix_hash": "abcd",
            "scenes": {}
        }"#;
    let legacy_pack: Package = serde_json::from_str(legacy).unwrap();
    assert!(legacy_pack.pack_version.is_empty());
}
