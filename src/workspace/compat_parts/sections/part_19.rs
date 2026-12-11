
    #[test]
    fn sa_rules_are_not_applied_to_other_adapters()
    {
        let write_profile_fixture = |root: &Path| {
            let profiles = state_directory(root).join("profiles");
            fs::create_dir_all(&profiles).expect("create fixture");
            fs::write(
                profiles.join("p.json"),
                r#"{"version":1,"name":"p","mods":[{"id":"storyline_improvement","enabled":true,"load_order":100,"config":"x"},{"id":"proper_fixes_for_rosa_evolved","enabled":true,"load_order":110,"config":"y"}]}"#,
            )
            .expect("write fixture");
        };

        let iv_root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-iv-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&iv_root).expect("create fixture");
        fs::write(iv_root.join("GTAIV.exe"), b"exe").expect("write fixture");
        write_profile_fixture(&iv_root);
        assert!(check_profile_compat(&iv_root, "p")
            .expect("check")
            .is_empty());
        fs::remove_dir_all(&iv_root).expect("remove fixture");

        // Without a detected install the historical SA behaviour is unchanged.
        let unknown_root = env::temp_dir().join(format!(
            "sa-mod-manager-compat-unknown-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&unknown_root).expect("create fixture");
        write_profile_fixture(&unknown_root);
        assert!(!check_profile_compat(&unknown_root, "p")
            .expect("check")
            .is_empty());
        fs::remove_dir_all(&unknown_root).expect("remove fixture");
    }
