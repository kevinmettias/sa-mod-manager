
    #[test]
    fn bundle_round_trips_profile_and_mod_config()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-bundle-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("probe").join("source");
        fs::create_dir_all(&source).fixture("create fixture");
        fs::write(
            state.join("library").join("probe").join("import.json"),
            r#"{"version":1,"id":"probe","package":"x","file_count":1,"total_bytes":1,"source_tree_sha256":"sha256:bundle"}"#,
        )
        .fixture("write import identity");
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::write(
            state.join("mods").join("probe").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":"CLEO","kind":"cleo"}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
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
        profile.extra.insert(
            "skip_files".to_string(),
            serde_json::json!(["skip.cs"]),
        );
        write_profile_json(&root, &profile).fixture("write profile");
        write_separators(
            &state,
            "portable",
            &[Separator {
                id: "sep-1".to_string(),
                name: "Visuals".to_string(),
                position: 0,
            }],
        )
        .fixture("write separators");

        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        assert_eq!(export.mods, 1);
        fs::remove_file(state.join("profiles").join("portable.json")).fixture("remove profile");
        fs::remove_file(state.join("mods").join("probe").join("mod.json"))
            .fixture("remove config");

        let import = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
        .fixture("import");
        assert_eq!(import.profile, "restored");
        assert_eq!(import.imported_mods, 1);
        assert!(
            import.content_mismatches.is_empty(),
            "the matching local source is recognized"
        );
        let read = load_profile_for_edit(&root, "restored").fixture("read profile");
        assert_eq!(read.mods.len(), 1);
        let separators = read_separators(&state, "restored");
        assert_eq!(separators.len(), 1, "the separator travels with the bundle");
        assert_eq!(separators[0].name, "Visuals");
        assert_eq!(
            read.extra
                .get("skip_files")
                .and_then(serde_json::Value::as_array)
                .map(Vec::len),
            Some(1)
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
