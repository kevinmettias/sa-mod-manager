
    #[test]
    fn a_game_version_change_marks_the_environment_stale()
    {
        let root = fixture();
        write_version_record(&root, "1.0 US");
        let report = build_environment(&root, "p").fixture("build");
        let manifest = read_manifest(&root, "p")
            .fixture("read manifest")
            .fixture("manifest");
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            manifest.game_version.as_deref(),
            Some("gta-sa:sa-1.0:1.0 US")
        );
        let status = environment_status(&root, "p").fixture("status");
        assert!(!status.stale);
        assert!(!status.game_version_changed);

        write_version_record(&root, "1.01 EU");
        let status = environment_status(&root, "p").fixture("status after update");
        assert!(status.game_version_changed);
        assert!(
            status.stale,
            "a game update invalidates the environment even with the same profile"
        );
        assert_eq!(report.profile, "p");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
