
    #[test]
    fn update_mod_config_install_root_preserves_config_and_writes_optional()
    {
        let root = test_root("update_mod_config_root");
        let config_path = root.join("mod.json");
        fs::write(
            &config_path,
            r#"{
  "version": 1,
  "id": "test_mod",
  "package": "package.wrap",
  "enabled": true,
  "install_roots": [
    {
      "source": "old",
      "target": "modloader/old",
      "kind": "modloader",
      "enabled": true,
      "optional": false
    }
  ],
  "notes": ["keep me"]
}
"#,
        )
        .expect("the test fixture is created before this assertion reads it");
        let updated = ModInstallRootJson {
            source: "files/CLEO".to_string(),
            target: "CLEO".to_string(),
            kind: "cleo".to_string(),
            enabled: false,
            optional: true,
        };

        update_mod_config_install_root(&config_path, 0, &updated)
            .expect("the test fixture is created before this assertion reads it");

        let parsed = read_mod_config_json(&config_path)
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(parsed.install_roots[0].source, "files/CLEO");
        assert_eq!(parsed.install_roots[0].target, "CLEO");
        assert_eq!(parsed.install_roots[0].kind, "cleo");
        assert!(!parsed.install_roots[0].enabled);
        assert!(parsed.install_roots[0].optional);
        let text = fs::read_to_string(&config_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(text.contains("keep me"));
        remove_directory_if_exists(&root)
            .expect("the test fixture is created before this assertion reads it");
    }
