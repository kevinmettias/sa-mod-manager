
    #[test]
    fn plans_applies_and_rolls_back_a_manual_update()
    {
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
        let version_dir = state_directory(&game).join("game");
        fs::create_dir_all(&version_dir).fixture("version dir");
        fs::write(
            version_dir.join("version.json"),
            r#"{"version":1,"adapter":"gta-sa","variant":"sa-1.0-us","display":"1.0 US","detected_unix":1,"generation":1,"evidence":[]}"#,
        )
        .fixture("version record");
        let plan = build_update_plan(UpdatePlanRequest {
        game_root: &game,
        profile_name: "default",
        mod_id: Some("m"),
        include_dependencies: false,
        profile_only: false,
    }).fixture("plan");
        assert_eq!(plan.items.len(), 1);
        assert_eq!(plan.items[0].mod_id, "m");
        assert_eq!(
            plan.items[0].compatibility.as_deref(),
            Some("not-declared"),
            "the review plan evaluates compatibility against the installed version"
        );
        assert!(
            plan.notes
                .iter()
                .any(|note| note.contains("manual download")),
            "a source without a known download size is called out"
        );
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
        assert_eq!(applied.batch.status, "applied");
        assert!(
            applied.batch.items[0].captured_key.is_some(),
            "the rollback identity is recorded with the applied item"
        );
        assert!(
            applied.batch.profile_revision.is_some(),
            "the batch records the profile revision it started from"
        );
        let snapshot = state_directory(&game)
            .join("update")
            .join("snapshots")
            .join(format!("{}.json", applied.batch.batch_id));
        assert!(snapshot.is_file(), "the profile is snapshotted before applying");
        assert_eq!(
            applied.batch.snapshot.as_deref(),
            Some(snapshot.display().to_string().as_str())
        );
        assert!(applied
            .batch
            .notes
            .iter()
            .any(|note| note.contains("profile snapshot")));
        // A later edit changes the profile; a batch rollback must restore the
        // pre-update bundle, not just the mod sources.
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[],"launch_args":["-changed"]}"#,
        )
        .fixture("edit profile after apply");
        let batches = list_update_batches(&game).fixture("list batches");
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].batch_id, applied.batch.batch_id);
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .fixture("read source"),
            "two"
        );
        let rolled = rollback_update_batch(&game, &applied.batch.batch_id, Redeployment::Skip).fixture("rollback");
        assert_eq!(rolled.batch.status, "rolled-back");
        assert!(
            rolled
                .batch
                .notes
                .iter()
                .any(|note| note.contains("restored the pre-update profile snapshot"))
        );
        let restored_profile =
            read_profile_json(&profiles.join("default.json")).fixture("restored profile");
        assert!(
            restored_profile.launch_args.is_empty(),
            "the batch rollback restores the pre-update profile"
        );
        assert_eq!(
            fs::read_to_string(
                game.join(".sa-mod-manager")
                    .join("library")
                    .join("m")
                    .join("source")
                    .join("Mod.asi")
            )
            .fixture("read source"),
            "one"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
