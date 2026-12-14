
    #[test]
    fn a_game_version_change_marks_the_environment_stale()
    {
        let root = fixture();
        write_version_record(&root, "1.0 US");
        let report = build_environment(&root, "p").fixture("build");
        let manifest = read_manifest(&root, "p")
            .fixture("read manifest")
            .fixture("manifest");
        // The build's preflight detects the game it copies and records it, as
        // a run's does; the manifest names that game.
        assert!(manifest.game_version.is_some(), "the build records the game version");
        assert_eq!(manifest.game_version, current_game_version(&root));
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
