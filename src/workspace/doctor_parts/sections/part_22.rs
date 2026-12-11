
    #[test]
    fn gta_v_doctor_reports_scripts_and_mods_folder()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-v-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("GTA5.exe"), b"exe").expect("write fixture");
        fs::write(root.join("dinput8.dll"), b"dll").expect("write fixture");
        fs::write(root.join("ScriptHookV.dll"), b"dll").expect("write fixture");
        fs::create_dir_all(root.join("scripts")).expect("create fixture");
        fs::write(root.join("scripts").join("MyScript.net.dll"), b"dll")
            .expect("write fixture");
        fs::create_dir_all(root.join("BattlEye")).expect("create fixture");
        fs::create_dir_all(root.join("mods").join("update")).expect("create fixture");
        fs::write(root.join("mods").join("update").join("update.rpf"), b"rpf")
            .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert_eq!(report.profile, "default");
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-v.scripts.missing_dotnet_loader"));
        assert!(report.findings.iter().any(|finding| {
            finding.id == "gta-v.mods_folder" && finding.detail.contains("active")
        }));
        assert!(report
            .findings
            .iter()
            .any(|finding| finding.id == "gta-v.battleye"));
        remove_fixture(&root);
    }
