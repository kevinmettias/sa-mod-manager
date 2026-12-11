
    #[test]
    fn a_runtime_loader_hint_names_bootstrap_install_not_prepare_run()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-hint-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(
            state.join("profiles").join("default.json"),
            r#"{"version":1,"name":"default","mods":[{"id":"scripthookv","enabled":true,"load_order":100,"config":"x"}]}"#,
        )
        .expect("write fixture");

        let hint = provider_hint(
            &root,
            &[("scripthookv".to_string(), "dinput8.dll".to_string())],
        );
        assert!(hint.contains("bootstrap-install scripthookv"), "{hint}");
        assert!(!hint.contains("prepare-run"), "{hint}");

        let hint = provider_hint(
            &root,
            &[("scripthookv".to_string(), "ScriptHookV.dll".to_string())],
        );
        assert!(hint.contains("already enabled"), "{hint}");
        assert!(hint.contains("prepare-run"), "{hint}");
        assert!(!hint.contains("enable it in the profile"), "{hint}");
        assert!(!hint.contains("bootstrap-install"), "{hint}");

        let hint = provider_hint(
            &root,
            &[("other_mod".to_string(), "ScriptHookV.dll".to_string())],
        );
        assert!(hint.contains("enable it in the profile"), "{hint}");
        remove_fixture(&root);
    }
