    #[test]
    fn a_reimport_keeps_the_user_fields_of_a_mod_json_saved_with_a_byte_order_mark()
    {
        // A mod.json saved by Windows PowerShell or Notepad starts with a
        // UTF-8 byte-order mark. Every reader of mod.json takes it, but the
        // re-import read the old config as plain JSON, failed, and wrote the
        // new one without merging: the review approval and the hand-added
        // fields were lost.
        let root = test_root("import_bom_config");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("Cars");
        fs::create_dir_all(package.join("modloader").join("cars")).fixture("create fixture");
        fs::write(package.join("modloader").join("cars").join("car.dff"), b"car").fixture("write fixture");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let import = || {
            return import_package_with_options(&package, &options, OptionSelection::DeclaredOnly, RootRefresh::Keep);
        };
        import().fixture("import");
        let config_path = state_directory(&game_root).join("mods").join("cars").join("mod.json");
        let text = read_capped(&config_path, MAX_CONTROL_FILE_BYTES).fixture("read config");
        let mut config: serde_json::Value = serde_json::from_str(&text).fixture("parse config");
        config["review"] = serde_json::json!("approved");
        config["requires"] = serde_json::json!(["skygfx"]);
        let mut saved = "\u{feff}".to_string();
        saved.push_str(&serde_json::to_string_pretty(&config).fixture("serialize config"));
        fs::write(&config_path, saved).fixture("save with a byte-order mark");

        import().fixture("re-import");

        let config = read_mod_config_json(&config_path).fixture("read config");
        assert_eq!(config.review.as_deref(), Some("approved"), "the approval survives the re-import");
        assert_eq!(config.requires, vec!["skygfx".to_string()], "the hand-added requirement survives");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
