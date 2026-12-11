
    #[test]
    fn prepare_destination_dirs_creates_valid_dirs_and_rejects_escapes()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-prep-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let game_root = root.join("game");
        let source = root.join("source");
        fs::create_dir_all(source.join("nested")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&game_root).expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("left.txt"), "a").expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("nested/right.txt"), "b").expect("the test fixture is created before this assertion reads it");
        let files = collect_files_recursive(&source).expect("the test fixture is created before this assertion reads it");

        // A target under the game root is created and validated.
        let target = game_root.join("modloader");
        prepare_destination_dirs(
        DestinationPlan { source_abs: &source, target_root: &target, files: &files },
        JournalContext { game_root: &game_root, journal: &mut std::io::sink() },
    ).expect("the test fixture is created before this assertion reads it");
        assert!(target.join("nested").is_dir());

        // A target outside the game root is rejected before anything is created,
        // leaving no stray directory behind.
        let escaping = root.join("outside");
        let err = prepare_destination_dirs(
        DestinationPlan { source_abs: &source, target_root: &escaping, files: &files },
        JournalContext { game_root: &game_root, journal: &mut std::io::sink() },
    )
            .unwrap_err()
            .to_string();
        assert!(err.contains("escapes game root"), "{err}");
        assert!(!escaping.exists(), "rejected target must not be created");

        fs::remove_dir_all(&root).expect("the test fixture is created before this assertion reads it");
    }
