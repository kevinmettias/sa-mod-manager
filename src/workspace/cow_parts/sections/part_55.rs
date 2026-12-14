
    /// The fixture mod's library at import: `payload/mod.dat` and
    /// `payload/new.dat`, nine bytes.
    const IMPORTED_FILES: usize = 2;
    const IMPORTED_BYTES: u64 = 9;

    #[test]
    fn an_environment_is_not_built_from_a_profile_a_run_would_refuse()
    {
        // A native run refuses a profile whose mod library lost files since
        // the import ("library drifted"), as it refuses every preflight
        // blocker. An environment build ran no preflight: it copied what was
        // left, the mod went half-installed into an environment that called
        // itself current, and the launch went ahead.
        let root = fixture();
        let library = state_directory(&root).join("library").join("m");
        let record = serde_json::json!({
            "version": 1,
            "id": "m",
            "package": "x",
            "file_count": IMPORTED_FILES,
            "total_bytes": IMPORTED_BYTES,
        });
        fs::write(library.join("import.json"), record.to_string()).fixture("record the import");
        build_environment(&root, "p").fixture("a whole library builds");
        delete_environment(&root, "p").fixture("remove the environment");
        fs::remove_file(library.join("source").join("payload").join("new.dat")).fixture("lose a library file");

        let refused = build_environment(&root, "p");

        let message = refused.err().map_or_else(String::new, |err| err.to_string());
        assert!(message.contains("library drifted"), "{message}");
        assert!(!environment_root(&root, "p").exists(), "nothing is built");
        let forced = CowBuildOptions {
            force: ForceMode::Forced,
            ..CowBuildOptions::default()
        };
        build_environment_with_options(&root, "p", forced).fixture("forced, the build goes ahead");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
