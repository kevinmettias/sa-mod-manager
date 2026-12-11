
    #[test]
    fn copy_tree_copies_every_file_and_journals_it()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-copytree-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source");
        let target = game_root.join("modloader").join("dest");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        // Enough files to fan out across multiple copy workers.
        fs::create_dir_all(source.join("nested")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(journal_path.parent().expect("the test fixture is created before this assertion reads it")).expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root).expect("the test fixture is created before this assertion reads it");
        for idx in 0..PARALLEL_COPY_TEST_FILE_COUNT
        {
            // literal: allow test fixture value is the specimen under judgment
            let rel = if idx % PARALLEL_COPY_TEST_NESTING_MODULUS == 0 {
                // literal: allow test fixture value is the specimen under judgment
                format!("file-{idx:02}.txt")
            } else {
                format!("nested/file-{idx:02}.txt")
            };
            fs::write(source.join(rel), format!("payload-{idx}")).expect("the test fixture is created before this assertion reads it");
        }

        let mut journal = fs::File::create(&journal_path).expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &target, &mut context).expect("the test fixture is created before this assertion reads it");
        drop(journal);

        for idx in 0..PARALLEL_COPY_TEST_FILE_COUNT
        {
            // literal: allow test fixture value is the specimen under judgment
            let rel = if idx % PARALLEL_COPY_TEST_NESTING_MODULUS == 0 {
                // literal: allow test fixture value is the specimen under judgment
                format!("file-{idx:02}.txt")
            } else {
                format!("nested/file-{idx:02}.txt")
            };
            assert_eq!(
                fs::read_to_string(target.join(rel)).expect("the test fixture is created before this assertion reads it"),
                format!("payload-{idx}")
            );
        }
        let journal_text = fs::read_to_string(&journal_path).expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            journal_text
                .lines()
                .filter(|l| l.starts_with("new="))
                .count(),
            SAMPLE_ENTRY_COUNT
        );
        assert_eq!(
            journal_text
                .lines()
                .filter(|l| l.starts_with("copy="))
                .count(),
            SAMPLE_ENTRY_COUNT
        );
        fs::remove_dir_all(&game_root).expect("the test fixture is created before this assertion reads it");
    }
