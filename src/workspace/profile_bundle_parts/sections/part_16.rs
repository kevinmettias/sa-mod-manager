

    #[test]
    fn a_bundle_keeps_every_entry_the_profile_deploys()
    {
        // The profile reader gives an entry without `config` its default
        // mods/<id>/mod.json and the run deploys an entry whose id differs in
        // case from its config's. The bundle dropped both, and an update
        // rollback restores the profile through a bundle, so it deleted them.
        let root = bundle_root("entries");
        let state = state_directory(&root);
        for id in a_bundle_keeps_every_entry_the_profile_deploys_cases()
        {
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(config.parent().fixture("config dir")).fixture("create fixture");
            fs::write(
                &config,
                format!(r#"{{"version":1,"id":"{id}","package":"x","enabled":true,"install_roots":[]}}"#),
            )
            .fixture("write config");
        }
        fs::create_dir_all(state.join("profiles")).fixture("create profiles");
        fs::write(
            state.join("profiles").join("portable.json"),
            serde_json::json!({
                "version": 1,
                "name": "portable",
                "mods": [
                    {"id": "probe", "enabled": true, "load_order": 0},
                    {
                        "id": "SkyGfx",
                        "enabled": true,
                        "load_order": 1,
                        "config": state.join("mods").join("skygfx").join("mod.json"),
                    },
                ],
            })
            .to_string(),
        )
        .fixture("write profile");

        let export = export_profile_bundle(&root, "portable", None).fixture("export");
        import_profile_bundle(BundleImportRequest {
        game_root: &root,
        bundle_path: Path::new(&export.path),
        name_override: Some("restored"),
        force: false,
        activate: false,
    })
            .fixture("import");

        let restored = load_profile_for_edit(&root, "restored").fixture("read profile");
        let mut ids: Vec<String> = restored.mods.iter().map(|entry| entry.id.to_ascii_lowercase()).collect();
        ids.sort();
        assert_eq!(ids, vec!["probe".to_string(), "skygfx".to_string()]);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_bundle_keeps_every_entry_the_profile_deploys`, declared apart from the logic that reads them.
    fn a_bundle_keeps_every_entry_the_profile_deploys_cases() -> Vec<&'static str>
    {
        return vec!["probe", "skygfx"];
    }