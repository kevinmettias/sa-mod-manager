    /// Fixture folders under the temporary game root: the mod's data source,
    /// the game's data folder and the transaction backup folder.
    const SAMPLE_ROLLBACK_DATA_DIRECTORIES: [&str; 3] =
        ["source/data", "data", ".sa-mod-manager/backups/tx"];

    #[test]
    fn a_read_only_game_file_is_read_only_again_after_rollback()
    {
        // A player marks a config read-only so the game cannot rewrite their
        // settings. A run cleared the attribute to replace the file, and the
        // rollback restored the bytes but not the attribute: after one run
        // and its cleanup the game could overwrite the settings again.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-read-only-restored-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("data");
        let target = game_root.join("data");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        for relative in SAMPLE_ROLLBACK_DATA_DIRECTORIES
        {
            fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
        }
        fs::create_dir_all(journal_path.parent().fixture("journal parent")).fixture("create journals");
        fs::write(source.join("gta_sa.set"), "modded").fixture("write the mod's file");
        fs::write(source.join("other.cfg"), "modded").fixture("write the mod's other file");
        let dest = target.join("gta_sa.set");
        fs::write(&dest, "vanilla").fixture("write the original");
        fs::write(target.join("other.cfg"), "vanilla").fixture("write a writable original");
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

        crate::planning::rollback_journal(&journal_path, &game_root).fixture("roll back");

        assert_eq!(fs::read_to_string(&dest).fixture("read the restored file"), "vanilla");
        let is_read_only = |path: &Path| fs::metadata(path).fixture("stat").permissions().readonly();
        assert!(is_read_only(&dest), "the original's read-only attribute is restored");
        assert!(!is_read_only(&target.join("other.cfg")), "a writable original stays writable");
        sa_mod_manager_file_system::clear_read_only(&dest).fixture("let the fixture go");
        remove_fixture_tree(&game_root);
    }
