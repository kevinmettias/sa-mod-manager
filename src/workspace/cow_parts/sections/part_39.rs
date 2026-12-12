
    #[test]
    fn rebuild_keeps_the_old_environment_in_trash()
    {
        let root = fixture();
        build_environment(&root, "p").fixture("build");
        let report = rebuild_environment(&root, "p").fixture("rebuild");
        assert!(report.stats.overlay_files >= SAMPLE_OVERLAY_MIN);
        assert!(verify_environment(&root, "p").fixture("verify").ok);
        let trash = state_directory(&root).join("trash");
        assert!(trash.is_dir());
        assert!(fs::read_dir(&trash)
            .fixture("read trash")
            .next()
            .is_some());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
