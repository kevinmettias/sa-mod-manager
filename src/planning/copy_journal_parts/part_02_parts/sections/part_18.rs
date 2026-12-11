
    #[test]
    fn copies_a_single_file_install_root_into_the_target_directory()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-file-root-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("spreadfix.asi");
        let target = game_root.join("game");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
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
        fs::write(&source, b"asi")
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
        drop(journal);

        assert_eq!(
            fs::read(target.join("spreadfix.asi"))
                .expect("the test fixture is created before this assertion reads it"),
            b"asi"
        );
        let journal_text = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(journal_text.contains("new="), "{journal_text}");
        assert!(journal_text.contains("copy="), "{journal_text}");
        fs::remove_dir_all(&game_root)
            .expect("the test fixture is created before this assertion reads it");
    }
