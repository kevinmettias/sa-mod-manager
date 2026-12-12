
    #[test]
    fn bundle_import_reports_a_source_tree_identity_mismatch()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-bundle-identity-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("probe").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        let import_json = state.join("library").join("probe").join("import.json");
        fs::write(
            &import_json,
            r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:expected"}"#,
        )
        .fixture("write import identity");
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::write(
            state.join("mods").join("probe").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write config");
        let mut profile = ProfileJson {
            name: "portable".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "probe".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: state.join("mods").join("probe").join("mod.json"),
            root_overrides: BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");
        let export = export_profile_bundle(&root, "portable", None).fixture("export");

        // The local package was re-imported from different content after the
        // bundle was written.
        fs::write(
            &import_json,
            r#"{"version":1,"id":"probe","package":"x","file_count":2,"total_bytes":9,"source_tree_sha256":"sha256:different"}"#,
        )
        .fixture("change identity");
        let import = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
        .fixture("import");
        assert_eq!(import.content_mismatches, vec!["probe".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
