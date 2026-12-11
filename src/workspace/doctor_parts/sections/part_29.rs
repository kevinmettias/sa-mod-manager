
    #[test]
    fn missing_sa_bootstrap_names_an_imported_provider()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-sa-provider-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        let source = root.join("library").join("loader").join("source");
        fs::create_dir_all(&source).expect("create fixture");
        fs::write(source.join("vorbisFile.dll"), b"dll").expect("write fixture");
        let dir = state_directory(&root).join("mods").join("loader");
        fs::create_dir_all(&dir).expect("create fixture");
        let document = serde_json::json!({
            "version": 1,
            "id": "loader",
            "package": "x",
            "source_root": source.display().to_string(),
            "enabled": true,
            "install_roots": []
        });
        fs::write(dir.join("mod.json"), serde_json::to_string(&document).expect("json"))
            .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.id == "bootstrap.vorbisFile.dll.missing")
            .expect("missing loader finding");
        assert!(
            finding.detail.contains("imported mod `loader`"),
            "detail: {}",
            finding.detail
        );
        remove_fixture(&root);
    }
