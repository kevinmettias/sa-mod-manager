
    #[test]
    fn gta_iv_doctor_uses_the_active_profile_and_reports_runs()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-iv-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTAIV.exe"), b"exe").expect("write fixture");
        fs::write(
            root.join("ScriptHookDotNet.log"),
            "Loaded scripts\nException: NullReferenceException in MyScript\n",
        )
        .expect("write fixture");
        fs::create_dir_all(root.join("scripts")).expect("create fixture");
        fs::write(root.join("scripts").join("MyScript.net.dll"), b"dll")
            .expect("write fixture");
        fs::write(root.join("dinput8.dll"), b"dll").expect("write fixture");
        fs::write(root.join("dsound.dll"), b"dll").expect("write fixture");
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).expect("create fixture");
        fs::write(
            profiles.join("default.json"),
            r#"{"version":1,"name":"default","variant":"bogus","mods":[]}"#,
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert_eq!(report.profile, "default");
        assert!(!report.profile.contains("not managed"));
        // An unknown profile variant would block the launch; doctor names it.
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "launch.target"));
        // Script-log errors are surfaced as a warning with the offending line.
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-iv.log.errors"));
        // .net.dll scripts without their loaders are called out.
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-iv.scripts.missing_dotnet_loader"));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-iv.scripts.missing_scripthook"));
        // Two proxy loaders can double-load plugins.
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-iv.asi_loader_duplicate"));
        remove_fixture(&root);
    }
