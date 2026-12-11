
    #[test]
    fn doctor_checks_the_source_of_an_optional_selected_root()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-optional-source-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("gta_sa.exe"), b"exe").expect("write fixture");
        ensure_state(&root).expect("create state");
        let state = state_directory(&root);
        let config_dir = state.join("mods").join("optional-gone");
        fs::create_dir_all(&config_dir).expect("create fixture");
        let missing_source = state.join("library").join("optional-gone").join("source");
        let config_path = config_dir.join("mod.json");
        fs::write(
            &config_path,
            format!(
                r#"{{"version":1,"id":"optional-gone","package":"x","source_root":"{}","enabled":true,"included_options":["1080p +"],"install_roots":[{{"source":"1080p +/fonts.dat","target":"modloader/OptionalGone","kind":"modloader","enabled":true,"optional":true}}],"available_options":["1080p +"]}}"#,
                missing_source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            state.join("profiles").join("default.json"),
            format!(
                r#"{{"version":1,"name":"default","mods":[{{"id":"optional-gone","enabled":true,"load_order":100,"config":"{}"}}]}}"#,
                config_path.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report.findings.iter().any(|finding| {
            finding.id == "profile.missing_source" && finding.title.contains("optional-gone")
        }));
        remove_fixture(&root);
    }
