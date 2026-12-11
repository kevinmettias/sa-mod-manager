
    #[test]
    fn saints_row3_remastered_doctor_reports_cache_archives()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-doctor-sr3r-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(root.join("cache")).expect("create fixture");
        fs::create_dir_all(root.join("dumps")).expect("create fixture");
        fs::write(root.join("SRTTR.exe"), b"exe").expect("write fixture");
        fs::write(root.join("cache").join("characters.vpp_pc"), b"vpp")
            .expect("write fixture");
        fs::create_dir_all(root.join("dumps").join("SRTTR_20260101-000000"))
            .expect("create fixture");
        let build_id: Vec<u8> = "build-42"
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        fs::write(
            root.join("dumps")
                .join("SRTTR_20260101-000000")
                .join("build_id.txt"),
            build_id,
        )
        .expect("write fixture");

        let report = collect_doctor_report(&root).expect("doctor report");
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.remastered_archives"
                && finding.detail.contains("1 .vpp_pc")
        }));
        assert!(report.findings.iter().any(|finding| {
            finding.id == "saints-row.crash_dumps" && finding.detail.contains("build-42")
        }));
        remove_fixture(&root);
    }
