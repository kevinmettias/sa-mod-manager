
    #[test]
    fn the_completion_gate_measures_what_it_can_and_names_manual_items()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gate-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = root.join("source");
        fs::create_dir_all(source.join("framework")).fixture("create fixture");
        fs::create_dir_all(source.join("cleo")).fixture("create fixture");
        fs::write(source.join("cleo").join("a.cs"), b"script").fixture("write fixture");
        fs::write(source.join("framework").join("d3d9.dll"), b"proxy")
            .fixture("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"review":"needs-review","install_roots":[{{"source":"cleo","target":"CLEO","kind":"cleo","enabled":true,"optional":false}},{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}],"manual_payloads":[{{"path":"a.img","tool":"OpenIV","reason":"archive"}}],"package_metadata":[{{"source":"fabric.mod.json","format":"fabric","id":"m","version":"1.0.0","dependencies":[{{"id":"helpermod","kind":"requires","mandatory":true,"version":">=2.0"}}]}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        // An imported but disabled provider whose version cannot satisfy m's
        // requirement: a warning-level dependency item, not a blocked one.
        fs::create_dir_all(state.join("mods").join("h")).fixture("create fixture");
        fs::write(
            state.join("mods").join("h").join("mod.json"),
            r#"{"version":1,"id":"h","package":"x","enabled":false,"install_roots":[],"package_metadata":[{"source":"fabric.mod.json","format":"fabric","id":"helpermod","version":"1.0.0","dependencies":[]}]}"#,
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: BTreeMap::new(),
        });
        // The gate's save-protection rung resolves the adapter's save root. Give
        // the fixture its own root so this test does not depend on whether the
        // machine running it has a GTA SA save folder.
        let save_root = root.join("save-fixture");
        fs::create_dir_all(&save_root).fixture("create save root");
        profile.extra.insert(
            "save_policy".to_string(),
            serde_json::json!({
                "mode": "snapshot",
                "retention": SAMPLE_RETENTION,
                "save_root": save_root.display().to_string()
            }),
        );
        write_profile_json(&root, &profile).fixture("write profile");

        let report = collect_completion_gate(&root, "p").fixture("gate");
        assert_eq!(report.items.len(), SAMPLE_ITEM_COUNT);
        let item = |id: &str| {
            report
                .items
                .iter()
                .find(|item| item.id == id)
                .fixture("item")
        };
        assert_eq!(item("inventory").status, GateStatus::Attention);
        assert!(item("inventory")
            .evidence
            .iter()
            .any(|line| line.contains("awaiting review: m")));
        assert!(
            item("inventory")
                .evidence
                .iter()
                .any(|line| line.contains("root(s)") && line.contains("step(s)")),
            "a pending review names its shape, roots and steps: {:?}",
            item("inventory").evidence
        );
        assert_eq!(
            item("environment").status,
            GateStatus::Ok,
            "a native profile does not need an environment"
        );
        assert_eq!(item("requirements").status, GateStatus::Attention);
        assert!(
            item("requirements")
                .evidence
                .iter()
                .any(|line| line == "m: 1 step(s) (OpenIV)"),
            "the gate names who carries the manual steps: {:?}",
            item("requirements").evidence
        );
        assert_eq!(item("runtime").status, GateStatus::Attention);
        assert!(item("runtime").detail.contains("1 missing"));
        assert!(
            item("runtime")
                .evidence
                .iter()
                .any(|line| line.contains("bootstrap-install m")),
            "a missing runtime file names how to install it: {:?}",
            item("runtime").evidence
        );
        assert_eq!(item("preflight").status, GateStatus::Blocked);
        assert_eq!(item("dependencies").status, GateStatus::Attention);
        assert!(
            item("dependencies").detail.contains("1 version-mismatched"),
            "{}",
            item("dependencies").detail
        );
        assert!(
            item("dependencies")
                .evidence
                .iter()
                .any(|line| line.contains("helpermod") && line.contains("version-mismatch")),
            "the mismatched provider is named: {:?}",
            item("dependencies").evidence
        );
        assert_eq!(item("conflicts").status, GateStatus::Ok);
        assert_eq!(item("deploy").status, GateStatus::Unknown);
        assert_eq!(item("saves").status, GateStatus::Ok);
        assert_eq!(report.summary.manual, SAMPLE_MANUAL_COUNT);
        assert!(render_completion_gate_markdown(&report).contains("[blocked]"));

        record_deploy_event(&root, "prepared", "p", Path::new("a.journal"))
            .fixture("record prepared");
        record_deploy_event(&root, "rolled-back", "", Path::new("a.journal"))
            .fixture("record rollback");
        let report = collect_completion_gate(&root, "p").fixture("gate after history");
        let deploy = report
            .items
            .iter()
            .find(|item| item.id == "deploy")
            .fixture("deploy item");
        assert_eq!(deploy.status, GateStatus::Ok);
        assert!(deploy.detail.contains("deploy and restore recorded"));
        assert!(
            deploy.detail.contains("current profile revision"),
            "evidence is tied to the revision that was deployed: {}",
            deploy.detail
        );
        assert!(
            deploy.detail.contains("recorded journal has since been pruned"),
            "a pruned journal is named as such: {}",
            deploy.detail
        );
        assert!(
            deploy.evidence.iter().all(|line| line.contains("since pruned")),
            "the evidence path says it is pruned: {:?}",
            deploy.evidence
        );
        fs::write(root.join("a.journal"), b"{}").fixture("write journal");
        let report = collect_completion_gate(&root, "p").fixture("gate with retained journal");
        let deploy = report
            .items
            .iter()
            .find(|item| item.id == "deploy")
            .fixture("deploy item");
        assert!(
            !deploy.detail.contains("has since been pruned"),
            "a retained journal is not called pruned: {}",
            deploy.detail
        );

        profile.mods[0].load_order = SAMPLE_SECOND_LOAD_ORDER;
        write_profile_json(&root, &profile).fixture("change profile");
        let report = collect_completion_gate(&root, "p").fixture("gate after change");
        let deploy = report
            .items
            .iter()
            .find(|item| item.id == "deploy")
            .fixture("deploy item");
        assert_eq!(
            deploy.status,
            GateStatus::Attention,
            "a profile changed after its deploy is not validated by it"
        );
        assert!(deploy.detail.contains("profile changed since"), "{}", deploy.detail);

        let other = ProfileJson {
            name: "q".to_string(),
            ..Default::default()
        };
        write_profile_json(&root, &other).fixture("write other profile");
        let report = collect_completion_gate(&root, "q").fixture("gate other");
        let deploy = report
            .items
            .iter()
            .find(|item| item.id == "deploy")
            .fixture("deploy item");
        assert_eq!(
            deploy.status,
            GateStatus::Unknown,
            "another profile's deploy is not evidence for this one"
        );
        assert!(deploy.detail.contains("last run: none recorded"));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
