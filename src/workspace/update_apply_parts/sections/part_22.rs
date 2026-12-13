
    #[test]
    fn a_mod_whose_restore_fails_keeps_the_config_of_its_live_files()
    {
        // The batch rollback re-imports the pre-update profile snapshot with
        // force, which also rewrote the mod's mod.json. When the mod's own
        // restore had just failed, its source stayed at the new version while
        // its config described the old one.
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        }).fixture("import v1");
        set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).fixture("set version");
        let source = ModUpdateSource {
            kind: "manual".to_string(),
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, "m", Some(&source)).fixture("set source");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("write profile");
        let config_path = state_directory(&game).join("mods").join("m").join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game, "default", &config_path).fixture("add m");
        let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: Some("m"),
        include_dependencies: false,
        profile_only: false,
    }).fixture("plan");
        let mut archives = BTreeMap::new();
        archives.insert("m".to_string(), v2.clone());
        let applied = apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id: &plan.plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    })
            .fixture("apply");
        let key = applied.batch.items[0].captured_key.clone().fixture("captured key");
        let library = state_directory(&game).join("library").join("m");
        fs::write(
            library.join("versions").join(&key).join("source").join("Mod.asi"),
            b"damaged",
        )
        .fixture("damage the captured version");

        let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");

        assert_eq!(rolled.batch.items[0].status, "rollback-failed");
        assert_eq!(
            fs::read_to_string(library.join("source").join("Mod.asi")).fixture("read source"),
            "two",
            "the live source stays at the new version"
        );
        let config = read_mod_config_json(&config_path).fixture("read config");
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            config.release_version.as_deref(),
            Some("2.0"),
            "the config still describes the files it deploys"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_applied_update_no_longer_reports_itself_available()
    {
        // Applying 1.0 -> 2.0 wrote the new version to mod.json but left the
        // update check's cached result, so the badge, the panel and `update
        // status` still offered 1.0 -> 2.0 until the owner checked again.
        let UpdateFixture { root, v1, v2 } = fixture();
        let game = root.join("game");
        let options = CommandOptions {
            game_root: game.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some("m"),
        }).fixture("import v1");
        set_mod_release_version(&game, "m", Some("1.0"), Some("numeric")).fixture("set version");
        let source = ModUpdateSource {
            kind: "manual".to_string(),
            manual_latest_version: Some("2.0".to_string()),
            confirmed: true,
            ..Default::default()
        };
        set_mod_update_source(&game, "m", Some(&source)).fixture("set source");
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("create profiles");
        fs::write(profiles.join("default.json"), r#"{"version":1,"name":"default","mods":[]}"#)
            .fixture("write profile");
        let config_path = state_directory(&game).join("mods").join("m").join("mod.json");
        crate::workspace::add_mod_to_profile_json(&game, "default", &config_path).fixture("add m");
        let plan = build_update_plan(UpdatePlanRequest {
            game_root: &game,
            profile_name: "default",
            mod_id: Some("m"),
            include_dependencies: false,
            profile_only: false,
        })
        .fixture("plan");
        assert_eq!(
            crate::workspace::read_update_cache(&game).get("m").map(|item| item.status.clone()).as_deref(),
            Some("update-available")
        );
        let mut archives = BTreeMap::new();
        archives.insert("m".to_string(), v2.clone());

        apply_update_plan(UpdateApplyRequest {
            game_root: &game,
            plan_id: &plan.plan_id,
            archives: &archives,
            redeploy: false,
            stop_on_error: false,
            progress: None,
        })
        .fixture("apply");

        let cached = crate::workspace::read_update_cache(&game);
        assert!(
            cached.get("m").is_none_or(|item| item.status != "update-available"),
            "the applied update is not offered again: {:?}",
            cached.get("m").map(|item| (&item.current_version, &item.status))
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
