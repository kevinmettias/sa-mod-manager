
    #[test]
    fn doctor_reports_missing_runtime_layer_files_for_the_active_profile()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-runtime-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source").join("framework")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("source").join("framework").join("d3d9.dll"), b"proxy")
            .fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config_path = state.join("mods").join("m").join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"m","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"framework","target":".","kind":"bootstrap","enabled":true,"optional":false}}]}}"#,
                root.join("source").display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = crate::prelude::ProfileJson {
            name: "default".to_string(),
            ..Default::default()
        };
        profile.mods.push(crate::prelude::ProfileModEntry {
            id: "m".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: std::collections::BTreeMap::new(),
        });
        crate::prelude::write_profile_json(&root, &profile).fixture("write profile");

        let report = collect_doctor_report(&root).fixture("doctor");
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.id == "runtime-layer-missing"),
            "a missing runtime file is reported"
        );
        assert!(
            report.summary.warnings >= 1,
            "the summary counts findings appended after the adapter report: {:?}",
            report.summary
        );

        let mut seeded = vec![Finding {
            id: "adapter-runtime".to_string(),
            severity: Severity::Warning,
            category: "runtime".to_string(),
            title: "d3d9.dll is missing".to_string(),
            detail: String::new(),
            evidence: Vec::new(),
            suppressed: false,
            suggested_fix: None,
        }];
        collect_runtime_layer_findings(&root, &root, &mut seeded);
        assert!(
            !seeded
                .iter()
                .any(|finding| finding.id == "runtime-layer-missing"),
            "a file another finding already names is not repeated"
        );

        fs::write(root.join("d3d9.dll"), b"proxy").fixture("install fixture");
        let report = collect_doctor_report(&root).fixture("doctor again");
        assert!(
            !report
                .findings
                .iter()
                .any(|finding| finding.id == "runtime-layer-missing"),
            "an installed identical file clears the finding"
        );
        // Windows can report DirectoryNotEmpty while a just-read fixture or its
        // hash-cache entry is still being finalized. A failing cleanup here
        // fails the test, so retry it instead of asserting once.
        let mut removed = false;
        for _ in 0..WAIT_ATTEMPTS
        {
            if fs::remove_dir_all(&root).is_ok()
            {
                removed = true;
                break;
            }
            std::thread::yield_now();
        }
        assert!(removed, "test fixture directory could not be removed");
    }
