

    #[test]
    fn a_failed_dependency_skips_its_dependent()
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
        for id in a_failed_dependency_skips_its_dependent_cases()
        {
            import_package_with_options_as(ImportRequest {
            package: &v1,
            options: &options,
            include_all_options: false,
            refresh_roots: false,
            as_id: Some(id),
        })
                .fixture("import");
        }
        let profiles = state_directory(&game).join("profiles");
        fs::create_dir_all(&profiles).fixture("profiles");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .fixture("profile");
        let plan_id = "plan-deps";
        let plan = serde_json::json!({
            "version": 1,
            "plan_id": plan_id,
            "created_unix": 1,
            "profile": "default",
            "items": [
                {
                    "mod_id": "dep",
                    "to_version": "2.0",
                    "source_kind": "manual",
                    "include": true,
                    "is_dependency": true,
                    "dependency_of": ["m"]
                },
                {
                    "mod_id": "m",
                    "to_version": "2.0",
                    "source_kind": "manual",
                    "include": true,
                    "is_dependency": false,
                    "dependency_of": []
                }
            ],
            "skipped": [],
            "notes": []
        });
        let plans = state_directory(&game).join("update").join("plans");
        fs::create_dir_all(&plans).fixture("plans");
        fs::write(
            plans.join(format!("{plan_id}.json")),
            serde_json::to_string(&plan).fixture("plan"),
        )
        .fixture("write plan");
        let mut archives = BTreeMap::new();
        archives.insert("dep".to_string(), root.join("missing-dep.zip"));
        archives.insert("m".to_string(), v2.clone());
        let applied =
            apply_update_plan(UpdateApplyRequest {
        game_root: &game,
        plan_id,
        archives: &archives,
        redeploy: false,
        stop_on_error: false,
        progress: None,
    }).fixture("apply");
        let statuses: BTreeMap<&str, &str> = applied
            .batch
            .items
            .iter()
            .map(|item| (item.mod_id.as_str(), item.status.as_str()))
            .collect();
        assert_eq!(statuses["dep"], "failed");
        assert_eq!(statuses["m"], "skipped-dependency-failed");
        // The dependent was not imported despite its valid archive.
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


    /// Cases for `a_failed_dependency_skips_its_dependent`, declared apart from the logic that reads them.
    fn a_failed_dependency_skips_its_dependent_cases() -> Vec<&'static str>
    {
        return vec!["dep", "m"];
    }