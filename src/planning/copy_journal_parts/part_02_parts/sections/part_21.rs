
    #[test]
    fn single_file_root_is_incremental_like_a_tree()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-incremental-file-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("Plugin.asi");
        let dest = game_root.join("Plugin.asi");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        fs::create_dir_all(source.parent().expect("source parent"))
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&backup_root)
            .expect("the test fixture is created before this assertion reads it");
        fs::create_dir_all(journal_path.parent().expect("journal parent"))
            .expect("the test fixture is created before this assertion reads it");
        fs::write(&source, "same")
            .expect("the test fixture is created before this assertion reads it");
        fs::write(&dest, "same")
            .expect("the test fixture is created before this assertion reads it");

        let mut journal = fs::File::create(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };
        apply_copy_tree_with_journal(&source, &game_root, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        let first = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(!first.contains("copy="), "identical single file must not be copied: {first}");
        assert!(!first.contains("backup="), "identical single file must not be backed up: {first}");

        fs::write(&source, "changed")
            .expect("the test fixture is created before this assertion reads it");
        apply_copy_tree_with_journal(&source, &game_root, &mut context)
            .expect("the test fixture is created before this assertion reads it");
        drop(journal);
        let second = fs::read_to_string(&journal_path)
            .expect("the test fixture is created before this assertion reads it");
        assert!(second.contains("copy="), "changed single file must be copied: {second}");
        assert!(second.contains("backup="), "changed single file must be backed up: {second}");
        assert_eq!(
            fs::read_to_string(&dest)
                .expect("the test fixture is created before this assertion reads it"),
            "changed"
        );
        assert_eq!(
            fs::read_to_string(backup_root.join("Plugin.asi"))
                .expect("the test fixture is created before this assertion reads it"),
            "same"
        );
        remove_fixture_tree(&game_root);
    }
