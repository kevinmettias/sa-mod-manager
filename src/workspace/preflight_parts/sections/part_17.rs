
    #[test]
    fn a_missing_original_package_is_reported_without_blocking()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-preflight-package-gone-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("moved").join("source");
        fs::create_dir_all(source.join("files")).fixture("create fixture");
        fs::write(source.join("files").join("a.cs"), b"script").fixture("write fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").fixture("write fixture");
        let config_path = state.join("mods").join("moved").join("mod.json");
        fs::create_dir_all(config_path.parent().fixture("config parent"))
            .fixture("create fixture");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"moved","package":"Z:/deleted/download.7z","source_root":"{}","enabled":true,"shape":"mixed","review":"auto","install_roots":[{{"source":"files","target":"CLEO","kind":"cleo","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .fixture("write fixture");
        let mut profile = ProfileJson {
            name: "p".to_string(),
            ..Default::default()
        };
        profile.mods.push(ProfileModEntry {
            id: "moved".to_string(),
            enabled: true,
            load_order: SAMPLE_LOAD_ORDER,
            config: config_path,
            root_overrides: std::collections::BTreeMap::new(),
        });
        write_profile_json(&root, &profile).fixture("write profile");

        let report = preflight_profile(&root, "p", ForceMode::Unforced).fixture("preflight");
        assert!(!report.is_blocked(), "{:?}", report.blockers);
        assert!(
            report
                .warnings
                .iter()
                .any(|warning| warning.contains("original package")
                    && warning.contains("deleted/download.7z")),
            "a moved download is named: {:?}",
            report.warnings
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
