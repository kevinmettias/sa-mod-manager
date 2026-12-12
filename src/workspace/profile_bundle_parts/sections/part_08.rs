
    #[test]
    fn a_bundle_carries_the_profiles_modloader_priorities()
    {
        // A run layers the profile's ModLoader priority overrides onto
        // modloader.ini, and 0 puts a folder in IgnoreMods. The bundle left
        // them out, so the imported profile loaded mods the owner turned off.
        let root = bundle_root("priorities");
        let state = state_directory(&root);
        write_empty_profile(&root, "portable");
        write_modloader_overrides(&state, "portable", &BTreeMap::from([("skygfx".to_string(), 0)]))
            .fixture("write overrides");

        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
            .fixture("import");

        assert_eq!(read_modloader_overrides(&state, "restored").get("skygfx"), Some(&0));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
