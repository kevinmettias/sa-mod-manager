
    #[test]
    fn an_update_imported_under_the_mods_id_keeps_its_chosen_options()
    {
        // An update archive is named for its release (`SkyGFX-4.2b`) and is
        // imported with the mod's id (`--as skygfx`). The stored option
        // selection was looked up by the archive's own name, so it came back
        // empty and the update silently dropped the options the user chose.
        let root = test_root("update_keeps_options");
        let game_root = root.join("game");
        fs::create_dir_all(&game_root).fixture("create fixture");
        fs::write(game_root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let package = root.join("SkyGFX-4.2b");
        fs::create_dir_all(package.join("modloader").join("skygfx")).fixture("create fixture");
        fs::write(package.join("modloader").join("skygfx").join("a.dff"), b"a").fixture("write fixture");
        let config = state_directory(&game_root).join("mods").join("skygfx").join("mod.json");
        fs::create_dir_all(config.parent().fixture("parent")).fixture("create fixture");
        fs::write(
            &config,
            r#"{"version":1,"id":"skygfx","package":"SkyGFX-4.1.zip","included_options":["Optionals/HD"]}"#,
        )
        .fixture("write the mod's stored selection");
        let options = CommandOptions {
            game_root: game_root.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };

        let prepared = prepare_import_with_id(
            &package,
            &options,
            OptionSelection::DeclaredOnly,
            Some("skygfx"),
        )
            .fixture("prepare the update");
        assert_eq!(
            prepared.plan.included_options,
            vec!["Optionals/HD".to_string()],
            "the mod's chosen options carry over to its update"
        );
        remove_directory_if_exists(&root).fixture("remove fixture");
    }
