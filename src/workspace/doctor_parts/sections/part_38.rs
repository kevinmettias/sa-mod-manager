    #[test]
    fn doctor_names_an_environment_whose_profile_is_gone()
    {
        // A backup restore drops a profile created after the backup and
        // leaves its built environment, a full copy of the game, in
        // deployments/. Nothing launches, rebuilds or cleans it up, and no
        // view listed it, so it stayed on disk unseen.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-orphan-environment-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("profiles")).fixture("create fixture");
        fs::write(state.join("profiles").join("kept.json"), b"{\"name\":\"kept\",\"mods\":[]}")
            .fixture("write fixture");
        for profile in ["kept", "gone"]
        {
            let environment = state.join("deployments").join(profile).join("root");
            fs::create_dir_all(&environment).fixture("create fixture");
            fs::write(environment.join("gta_sa.exe"), b"exe").fixture("write fixture");
        }

        let report = collect_doctor_report(&root).fixture("doctor report");

        let named: Vec<&Finding> = report
            .findings
            .iter()
            .filter(|finding| finding.id.starts_with("environment.") && finding.id.ends_with(".orphaned"))
            .collect();
        assert_eq!(named.len(), 1, "only the environment without a profile: {named:?}");
        let fix = named.first().and_then(|finding| finding.suggested_fix.as_deref());
        assert!(fix.is_some_and(|fix| fix.contains("environment delete gone --yes")), "{named:?}");
        remove_fixture(&root);
    }
