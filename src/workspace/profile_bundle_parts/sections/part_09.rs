
    #[test]
    fn importing_over_a_profile_replaces_its_separators_and_priorities()
    {
        // `--force` replaced the profile json but kept the old profile's
        // priority overrides, and its separators when the bundle had none,
        // so the imported profile ran with another profile's IgnoreMods and
        // showed its separators over a different mod list.
        let root = bundle_root("replace-companions");
        let state = state_directory(&root);
        write_empty_profile(&root, "source");
        write_empty_profile(&root, "target");
        write_modloader_overrides(&state, "target", &BTreeMap::from([("skygfx".to_string(), 0)]))
            .expect("write overrides");
        write_separators(
            &state,
            "target",
            &[Separator {
                id: "sep-1".to_string(),
                name: "Old".to_string(),
                position: 0,
            }],
        )
        .expect("write separators");

        let export = export_profile_bundle(&root, "source", None).expect("export");
        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("target"),
        force: true,
        activate: false,
    })
            .expect("import");

        assert!(read_modloader_overrides(&state, "target").is_empty(), "no stale overrides");
        assert!(read_separators(&state, "target").is_empty(), "no stale separators");
        fs::remove_dir_all(&root).expect("remove fixture");
    }
