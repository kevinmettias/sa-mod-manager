
    #[test]
    fn doctor_reports_steam_install_state_and_special_k_blacklists()
    {
        let library = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-tools-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = library
            .join("steamapps")
            .join("common")
            .join("Probe Game");
        fs::create_dir_all(&game_root).expect("create fixture");
        let steamapps = library.join("steamapps");
        fs::write(
            steamapps.join("appmanifest_42.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"2\"\n\t\"installdir\"\t\t\"Probe Game\"\n}\n",
        )
        .expect("write manifest");
        let special_k = library.join("SpecialK");
        fs::create_dir_all(special_k.join("Global")).expect("create fixture");
        fs::write(
            special_k.join("Global").join("blacklist.ini"),
            "common\\\\Probe Game\n",
        )
        .expect("write blacklist");

        let mut findings = Vec::new();
        collect_environment_integration_findings(&game_root, Some(&special_k), &mut findings);
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "steam-app-not-installed"
                    && finding.severity == Severity::Warning),
            "{findings:?}"
        );
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "special-k-blacklisted"),
            "{findings:?}"
        );

        // The case the old check missed: a game SK does not blacklist is
        // injected, and a crash log is the evidence it hurt.
        fs::write(special_k.join("Global").join("blacklist.ini"), "")
            .expect("clear blacklist");
        let logs = special_k
            .join("Profiles")
            .join("Probe Game")
            .join("logs");
        fs::create_dir_all(&logs).expect("create profile logs");
        fs::write(logs.join("crash.log"), "Exception caught\nGame crashed\n")
            .expect("write crash log");
        let mut findings = Vec::new();
        collect_environment_integration_findings(&game_root, Some(&special_k), &mut findings);
        assert!(
            findings
                .iter()
                .any(|finding| finding.id == "special-k-injection-crash"),
            "{findings:?}"
        );

        fs::write(
            steamapps.join("appmanifest_42.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"42\"\n\t\"name\"\t\t\"Probe Game\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Probe Game\"\n}\n",
        )
        .expect("write installed manifest");
        let mut findings = Vec::new();
        collect_environment_integration_findings(&game_root, None, &mut findings);
        assert!(
            !findings
                .iter()
                .any(|finding| finding.id.starts_with("steam-")),
            "{findings:?}"
        );
        fs::remove_dir_all(&library).expect("remove fixture");
    }
