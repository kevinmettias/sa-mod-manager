
    #[test]
    fn bundle_import_keeps_existing_in_place_source()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-profile-bundle-in-place-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let external = root.join("adopted").join("probe-mod");
        fs::create_dir_all(&external).fixture("create in-place fixture");
        fs::create_dir_all(state.join("mods").join("probe")).fixture("create fixture");
        fs::write(
            state.join("mods").join("probe").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"probe","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":".","target":"CLEO","kind":"cleo"}}]}}"#,
                external.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "linked".to_string(),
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

        let export = export_profile_bundle(&root, "linked", None).fixture("export");
        fs::remove_file(state.join("profiles").join("linked.json")).fixture("remove profile");
        fs::remove_file(state.join("mods").join("probe").join("mod.json"))
            .fixture("remove config");

        let import = import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("relinked"),
        force: false,
        activate: false,
    })
        .fixture("import");
        assert_eq!(import.imported_mods, 1);
        assert_eq!(import.in_place_sources, 1);
        assert!(import.missing_library.is_empty());
        let config_text = fs::read_to_string(state.join("mods").join("probe").join("mod.json"))
            .fixture("read imported config");
        let config: serde_json::Value =
            serde_json::from_str(&config_text).fixture("parse imported config");
        assert_eq!(
            config
                .get("source_root")
                .and_then(serde_json::Value::as_str),
            Some(external.display().to_string().as_str())
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
