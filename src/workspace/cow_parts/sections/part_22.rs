
    #[test]
    fn a_game_update_the_version_label_does_not_show_marks_the_environment_stale()
    {
        // A patch to an install outside Steam changes the exe but not the
        // display label, and has no build id. The manager counts it as a game
        // update (a new generation), but the environment's version key did
        // not change, so it kept running its copy of the old game.
        let root = fixture();
        let path = state_directory(&root).join("game").join("version.json");
        fs::create_dir_all(path.parent().fixture("version parent")).fixture("game dir");
        let record = |fingerprint: &str, generation: u64| {
            return format!(
                r#"{{"version":1,"adapter":"gta-sa","variant":"sa-1.0","display":"1.0 US","detected_unix":1,"generation":{generation},"exe_fingerprint":"{fingerprint}","evidence":[]}}"#
            );
        };
        let record_value_2 = record("gta_sa.exe:1:1", 1);
        fs::write(&path, record_value_2).fixture("write version record");
        build_environment(&root, "p").fixture("build");
        assert!(!environment_status(&root, "p").fixture("status").stale);

        let record_value = record("gta_sa.exe:2:2", SAMPLE_RECORD_SECS);
        fs::write(&path, record_value).fixture("record the update");

        let status = environment_status(&root, "p").fixture("status after update");
        assert!(status.game_version_changed, "the game was updated");
        assert!(status.stale);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
