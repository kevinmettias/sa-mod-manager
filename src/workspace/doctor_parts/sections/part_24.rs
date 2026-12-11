
    #[test]
    fn suppressed_findings_do_not_count()
    {
        let mut findings = Vec::new();
        FindingDraft::new("test", "test.info", Severity::Error, "noise")
            .suppressed(true)
            .push(&mut findings);
        let report = DoctorReport::new(DoctorReportSeed {
            game_root: Path::new("game"),
            profile: "default".to_string(),
            activated_profile: None,
            findings,
            latest_journal: None,
            last_run: None,
        });
        assert_eq!(report.summary.errors, 0);
        assert_eq!(report.exit_code(false), 0);
    }
