    #[test]
    fn a_read_only_game_file_is_replaced_and_restored()
    {
        // Files copied from a game disc keep the read-only attribute, and
        // Windows refuses to rename over a read-only file: every run or
        // install that deployed over one failed with "Access is denied".
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-read-only-destination-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("data");
        let target = game_root.join("data");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        for directory in [&source, &target, &backup_root]
        {
            fs::create_dir_all(directory).fixture("create fixture");
        }
        fs::create_dir_all(journal_path.parent().fixture("journal parent")).fixture("create journals");
        fs::write(source.join("handling.cfg"), "modded").fixture("write the mod's file");
        let dest = target.join("handling.cfg");
        fs::write(&dest, "vanilla").fixture("write the original");
        let mut permissions = fs::metadata(&dest).fixture("stat the original").permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&dest, permissions).fixture("mark the original read-only");
        fs::write(&journal_path, "version=1\n").fixture("start the journal");
        let mut journal = fs::OpenOptions::new()
            .append(true)
            .open(&journal_path)
            .fixture("open the journal");
        let mut context = CopyJournalContext {
            game_root: &game_root,
            backup_root: &backup_root,
            journal: &mut journal,
        };

        apply_copy_tree_with_journal(&source, &target, &mut context).fixture("deploy over the read-only file");
        drop(journal);

        assert_eq!(fs::read_to_string(&dest).fixture("read the deployed file"), "modded");
        crate::planning::rollback_journal(&journal_path, &game_root).fixture("roll back");
        assert_eq!(fs::read_to_string(&dest).fixture("read the restored file"), "vanilla");
        remove_fixture_tree(&game_root);
    }
