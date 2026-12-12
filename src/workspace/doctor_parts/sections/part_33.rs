
    #[test]
    fn doctor_reports_bootstrap_install_drift()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-bootstrap-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("source")).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        fs::write(root.join("source").join("loader.asi"), b"loader")
            .fixture("write fixture");
        let state = state_directory(&root);
        fs::create_dir_all(state.join("mods").join("m")).fixture("create fixture");
        let config = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "source_root": root.join("source").display().to_string(),
            "enabled": true,
            "install_roots": [{
                "source": ".",
                "target": ".",
                "kind": "bootstrap",
                "enabled": true,
                "optional": false
            }]
        });
        fs::write(state.join("mods").join("m").join("mod.json"), config.to_string())
            .fixture("write fixture");
        crate::workspace::install_bootstrap(&root, "m", DryRun::Apply).fixture("install");

        let mut findings = Vec::new();
        collect_bootstrap_install_findings(&root, &mut findings);
        assert!(findings.is_empty(), "a fresh install is healthy");

        fs::write(root.join("loader.asi"), b"tampered").fixture("write fixture");
        let mut findings = Vec::new();
        collect_bootstrap_install_findings(&root, &mut findings);
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "bootstrap-install-drift"),
            "{findings:?}"
        );

        // A manifest left by a crash in progress is reported as recoverable,
        // not as drift the user must reconcile by hand.
        let manifest_path = state.join("bootstrap-installs").join("m.json");
        let mut manifest: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(&manifest_path).fixture("read manifest"),
        )
        .fixture("parse manifest");
        manifest["in_progress"] = serde_json::json!(true);
        fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&manifest).fixture("serialize manifest"),
        )
        .fixture("write manifest");
        let mut findings = Vec::new();
        collect_bootstrap_install_findings(&root, &mut findings);
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "bootstrap-install-incomplete"),
            "{findings:?}"
        );
        remove_fixture(&root);
    }
