
    #[test]
    fn exit_code_is_healthy_warnings_or_errors()
    {
        let healthy = DoctorReport::new(DoctorReportSeed {
            game_root: Path::new("game"),
            profile: "default".to_string(),
            activated_profile: None,
            findings: Vec::new(),
            latest_journal: None,
            last_run: None,
        });
        assert_eq!(healthy.exit_code(false), 0);
        assert_eq!(healthy.exit_code(true), 0);

        let mut findings = Vec::new();
        FindingDraft::new("test", "test.warning", Severity::Warning, "warn")
            .push(&mut findings);
        let warning = DoctorReport::new(DoctorReportSeed {
            game_root: Path::new("game"),
            profile: "default".to_string(),
            activated_profile: None,
            findings,
            latest_journal: None,
            last_run: None,
        });
        assert_eq!(warning.exit_code(false), WARNING_EXIT_CODE);
        assert_eq!(warning.exit_code(true), 1);

        let mut findings = Vec::new();
        FindingDraft::new("test", "test.error", Severity::Error, "error")
            .push(&mut findings);
        let error = DoctorReport::new(DoctorReportSeed {
            game_root: Path::new("game"),
            profile: "default".to_string(),
            activated_profile: None,
            findings,
            latest_journal: None,
            last_run: None,
        });
        assert_eq!(error.exit_code(false), 1);
    }
