
    #[test]
    fn repeated_copy_to_one_destination_backs_up_only_the_original()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-backup-once-{}-{}",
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
        fs::create_dir_all(&source)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&target)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(
            journal_path
                .parent()
                .expect("the test fixture is created before this assertion reads it"),
        )
        .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("shared.txt"), "first")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(target.join("shared.txt"), "original")
            .expect("the test fixture is created before this assertion reads it");

        let mut journal = fs::File::create(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        fs::write(source.join("shared.txt"), "second")
            .expect("the test fixture is created before this assertion reads it");
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);

        let journal_text = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert_eq!(
            journal_text
                .lines()
                .filter(|line| line.starts_with("backup="))
                .count(),
            1
        );
        let backup = backup_root.join("modloader").join("dest").join("shared.txt");
        assert_eq!(
            fs::read_to_string(&backup)
                .expect("the test fixture is created before this assertion reads it"),
            "original"
        );
        assert_eq!(
            fs::read_to_string(target.join("shared.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "second"
        );
        fs::remove_dir_all(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }
