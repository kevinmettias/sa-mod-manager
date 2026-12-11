
    #[test]
    fn doctor_warns_about_a_missing_in_place_package_source()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-local-package-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","mods":[]}"#,
        )
        .expect("write fixture");
        let manifest_dir = state.join("local-packages").join("devmod");
        fs::create_dir_all(&manifest_dir).expect("create fixture");
        fs::write(
            manifest_dir.join("manifest.json"),
            serde_json::json!({
                "version": 1,
                "id": "devmod",
                "name": "devmod",
                "source": root.join("gone").display().to_string(),
                "target": "modloader/DevMod",
                "kind": "dev",
                "files": 1,
                "bytes": 1,
            })
            .to_string(),
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.id == "local-packages.devmod.source-missing")
            .expect("a missing in-place source is reported");
        assert_eq!(finding.severity, Severity::Warning);
        assert!(finding.evidence.iter().any(|evidence| evidence.contains("gone")));
        assert!(report.summary.warnings >= 1);
        remove_fixture(&root);
    }
