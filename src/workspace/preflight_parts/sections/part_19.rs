
    #[test]
    fn a_missing_library_source_is_a_finding_not_a_failed_preflight()
    {
        // The library check walked the mod's source folder to compare it with
        // its import record. With the folder gone (deleted by hand, a failed
        // move) the walk's error ended the whole preflight, so the owner got
        // a bare file-system error instead of the finding that names the mod.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-missing-library-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let library = state.join("library").join("gone");
        fs::create_dir_all(&library).fixture("create fixture");
        fs::write(
            library.join("import.json"),
            serde_json::json!({
                "version": 1,
                "id": "gone",
                "package": "x",
                "imported_unix": 1,
                // literal: allow: the fixture value is the specimen under judgment
                "entry_count": 2,
                "operation_count": 1,
                "archive_sha256": null,
                "source_tree_sha256": null,
                // literal: allow: the fixture value is the specimen under judgment
                "file_count": 2,
                // literal: allow: the fixture value is the specimen under judgment
                "total_bytes": 10
            })
            .to_string(),
        )
        .fixture("write import record");
        let config_dir = state.join("mods").join("gone");
        fs::create_dir_all(&config_dir).fixture("create fixture");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            serde_json::json!({
                "version": 1,
                "id": "gone",
                "package": "x",
                "source_root": library.join("source").display().to_string(),
                "enabled": true,
                "install_roots": [{"source": "files", "target": "CLEO", "kind": "cleo", "enabled": true, "optional": false}]
            })
            .to_string(),
        )
        .fixture("write fixture");
        fs::write(
            profiles.join("p.json"),
            serde_json::json!({
                "version": 1,
                "name": "p",
                // literal: allow: the fixture value is the specimen under judgment
                "mods": [{"id": "gone", "enabled": true, "load_order": 100, "config": config_path.display().to_string()}]
            })
            .to_string(),
        )
        .fixture("write fixture");

        let outcome = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight reports, not fails");
        assert!(
            outcome.blockers.iter().chain(outcome.warnings.iter()).any(|line| line.contains("gone")),
            "the missing library source is named: {:?} {:?}",
            outcome.blockers,
            outcome.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
