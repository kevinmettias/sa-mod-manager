
    #[test]
    fn an_older_bundle_without_priorities_keeps_the_profiles_own()
    {
        // A bundle written before bundles carried priority overrides says
        // nothing about them. Restoring such a pre-update snapshot over its
        // own profile must not take the overrides away.
        let root = bundle_root("older-bundle");
        let state = state_directory(&root);
        write_empty_profile(&root, "portable");
        write_modloader_overrides(&state, "portable", &BTreeMap::from([("skygfx".to_string(), 0)]))
            .fixture("write overrides");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        let mut bundle: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&export.path).fixture("read bundle")).fixture("parse bundle");
        bundle
            .as_object_mut()
            .fixture("bundle object")
            .remove("modloader_priority");
        fs::write(&export.path, bundle.to_string()).fixture("write older bundle");

        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("portable"),
        force: true,
        activate: false,
    })
            .fixture("import");

        assert_eq!(read_modloader_overrides(&state, "portable").get("skygfx"), Some(&0));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
