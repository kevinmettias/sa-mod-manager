    #[test]
    fn a_run_still_applied_is_named_before_another_is_prepared()
    {
        // `prepare-run solo` while profile `first`'s run was still applied
        // said nothing: the earlier run's mods stayed in the game folder, and
        // `solo` played with them. A permanent install, a rebuild and a state
        // restore all refuse in that state; a run stacks, so preflight names it.
        // The check is the same on every game, not only San Andreas.
        for exe in ["gta_sa.exe", "GTA5.exe"]
        {
            assert_applied_run_named(exe);
        }
    }

    fn assert_applied_run_named(exe: &str)
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-applied-run-{}-{}-{}",
            std::process::id(),
            unix_now(),
            exe
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(root.join(exe), b"exe").fixture("write fixture");
        let write_profile = |profile: &str, id: &str| {
            let source = state.join("library").join(id).join("source");
            fs::create_dir_all(&source).fixture("create fixture");
            fs::write(source.join(format!("{id}.txt")), id).fixture("write fixture");
            let config = state.join("mods").join(id).join("mod.json");
            fs::create_dir_all(state.join("mods").join(id)).fixture("create fixture");
            let document = serde_json::json!({
                "version": 1, "id": id, "package": "x", "source_root": source.display().to_string(), "enabled": true,
                "install_roots": [{"source": ".", "target": format!("modloader/{id}"), "kind": "modloader", "enabled": true, "optional": false}]
            });
            fs::write(&config, document.to_string()).fixture("write fixture");
            let mods = vec![serde_json::json!({"id": id, "enabled": true, "config": config.display().to_string()})];
            let profile_document = serde_json::json!({"version": 1, "name": profile, "mods": mods});
            fs::write(state.join("profiles").join(format!("{profile}.json")), profile_document.to_string())
                .fixture("write fixture");
        };
        write_profile("first", "car");
        write_profile("solo", "bike");
        let journal = crate::planning::materialize_profile_for_run_preflighted_with_force(
            &root,
            "first",
            Activation::LeaveInactive,
            ForceMode::Unforced,
        )
        .fixture("prepare the first run");
        let txid = journal.file_stem().and_then(OsStr::to_str).unwrap_or_default().to_string();

        let report = preflight_profile(&root, "solo", ForceMode::Unforced).fixture("preflight");

        assert!(
            report.warnings.iter().any(|warning| warning.contains("still applied") && warning.contains(&txid)),
            "{:?}",
            report.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
