
    #[test]
    fn a_protected_target_is_counted_apart_from_a_copiable_conflict()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-protected-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write exe");
        let mut configs = Vec::new();
        for (id, exe, shared) in
        [
            ("a", "exe-a", "one"),
            ("b", "exe-b", "two"),
        ]
        {
            let source = root.join("sources").join(id);
            fs::create_dir_all(source.join("payload")).fixture("create source");
            fs::write(source.join("payload").join("gta_sa.exe"), exe).fixture("write payload");
            fs::write(source.join("payload").join("settings.ini"), shared).fixture("write payload");
            let config_path = state_directory(&root)
                .join("mods")
                .join(id)
                .join("mod.json");
            fs::create_dir_all(config_path.parent().fixture("mod dir")).fixture("create mod dir");
            fs::write(
                &config_path,
                format!(
                    r#"{{"version":1,"id":"{id}","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"payload","target":".","kind":"direct","enabled":true,"optional":false}}]}}"#,
                    source.display().to_string().replace('\\', "\\\\")
                ),
            )
            .fixture("write config");
            configs.push(config_path);
        }
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        for (index, (id, config)) in [("a", &configs[0]), ("b", &configs[1])]
            .into_iter()
            .enumerate()
        {
            profile.mods.push(ProfileModEntry {
                id: id.to_string(),
                enabled: true,
                load_order: SAMPLE_LOAD_ORDER + index as i32,
                config: config.clone(),
                root_overrides: BTreeMap::new(),
            });
        }
        write_profile_json(&root, &profile).fixture("write profile");

        let report = collect_completion_gate(&root, "p").fixture("gate");
        let item = report
            .items
            .iter()
            .find(|item| item.id == "conflicts")
            .fixture("conflicts item");
        assert_eq!(item.status, GateStatus::Attention);
        assert!(
            item.detail.contains("1 conflicting target(s), 1 protected"),
            "{}",
            item.detail
        );
        assert!(
            item.evidence.iter().all(|line| line != "gta_sa.exe"),
            "protected targets are not evidence of an unresolved conflict: {:?}",
            item.evidence
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
