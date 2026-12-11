
    #[test]
    fn doctor_reports_unresolvable_winner_overrides()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-winner-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let source = state.join("library").join("a").join("source");
        fs::create_dir_all(source.join("files")).expect("create fixture");
        fs::write(source.join("files").join("x.cs"), b"x").expect("write fixture");
        fs::create_dir_all(state.join("mods").join("a")).expect("create fixture");
        fs::create_dir_all(state.join("profiles")).expect("create fixture");
        fs::write(
            state.join("mods").join("a").join("mod.json"),
            format!(
                r#"{{"version":1,"id":"a","package":"x","source_root":"{}","enabled":true,"install_roots":[{{"source":"files","target":"modloader/A","kind":"modloader","enabled":true,"optional":false}}]}}"#,
                source.display().to_string().replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");
        fs::write(
            state.join("profiles").join("default.json"),
            format!(
                r#"{{"version":1,"name":"default","mods":[{{"id":"a","enabled":true,"load_order":100,"config":"{}"}}],"winners":{{"modloader/*/x.cs":"b"}}}}"#,
                state
                    .join("mods")
                    .join("a")
                    .join("mod.json")
                    .display()
                    .to_string()
                    .replace('\\', "\\\\")
            ),
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.category == "winners"));
        remove_fixture(&root);
    }
