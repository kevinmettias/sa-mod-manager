
    #[test]
    fn identical_destination_is_skipped_and_changed_content_is_copied()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-incremental-{}-{}",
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
        fs::write(source.join("same.txt"), "same")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(target.join("same.txt"), "same")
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
        let first = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(!first.contains("copy="), "identical file must not be copied");
        assert!(!first.contains("backup="), "identical file must not be backed up");

        fs::write(source.join("same.txt"), "changed")
            .expect("the test fixture is created before this assertion reads it");
        apply_copy_tree_with_journal(&source, &target, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);
        let second = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(second.contains("copy="), "changed file must be copied");
        assert!(second.contains("backup="), "changed file must be backed up");
        assert_eq!(
            fs::read_to_string(target.join("same.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "changed"
        );
        assert_eq!(
            fs::read_to_string(backup_root.join("modloader").join("dest").join("same.txt"))
                .expect("the test fixture is created before this assertion reads it"),
            "same"
        );

        remove_fixture_tree(&game_root);
    }
