
    #[test]
    fn saints_row3_doctor_reports_changelist()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-sr3-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(root.join("SaintsRowTheThird.exe"), b"exe").expect("write fixture");
        fs::write(root.join("changelist.txt"), "985785\n").expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.changelist" && finding.title.contains("985785")
        }));
        remove_fixture(&root);
    }
