    /// Fixture folders under the temporary game root: the mod's data source,
    /// the game's data folder and the transaction backup folder.
    const SAMPLE_DATA_DIRECTORIES: [&str; 3] =
        ["source/data", "data", ".sa-mod-manager/backups/tx"];
    /// The same three folders when the mod ships scripts.
    const SAMPLE_SCRIPT_DIRECTORIES: [&str; 3] =
        ["source/scripts", "scripts", ".sa-mod-manager/backups/tx"];
    /// Every folder the state-destination fixture writes into.
    const SAMPLE_WRITE_DIRECTORIES: [&str; 5] = [
        "source/scripts",
        "source/.SA-Mod-Manager/profiles",
        ".sa-mod-manager/backups/tx",
        ".sa-mod-manager/profiles",
        ".sa-mod-manager/journals",
    ];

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
        for relative in SAMPLE_DATA_DIRECTORIES
        {
            fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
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

    const FILE_SHARE_READ: u32 = 0x1;
    #[cfg(windows)]
    #[test]
    fn a_game_file_held_open_for_a_moment_is_still_replaced()
    {
        // An antivirus scanner or indexer opens a freshly written file without
        // delete sharing for a moment, and Windows refuses to rename over it
        // until it lets go. The run renamed once and failed whole; the state
        // writes already retried that refusal.
        use std::os::windows::fs::OpenOptionsExt;
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-held-destination-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source").join("scripts");
        let target = game_root.join("scripts");
        let backup_root = game_root.join(".sa-mod-manager").join("backups").join("tx");
        let journal_path = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        for relative in SAMPLE_SCRIPT_DIRECTORIES
        {
            fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
        }
        fs::create_dir_all(journal_path.parent().fixture("journal parent")).fixture("create journals");
        fs::write(source.join("plugin.asi"), "modded").fixture("write the mod's file");
        let dest = target.join("plugin.asi");
        fs::write(&dest, "original").fixture("write the original");
        let scanner = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&dest)
            .fixture("a scanner opens the file");
        let released = std::thread::spawn(move || {
            // literal: allow: the fixture value is the specimen under judgment
            std::thread::sleep(std::time::Duration::from_millis(150)); // flakiness: allow: the sleep makes the file's modification time differ; the assertion reads that timestamp, not a fixed delay
            drop(scanner);
        });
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

        let deployed = apply_copy_tree_with_journal(&source, &target, &mut context);
        drop(journal);
        released.join().fixture("the scanner lets go");

        deployed.fixture("deploy once the scanner lets go");
        assert_eq!(fs::read_to_string(&dest).fixture("read the deployed file"), "modded");
        remove_fixture_tree(&game_root);
    }

    #[test]
    fn a_mod_never_writes_into_the_managers_own_state()
    {
        // The manager keeps its profiles, journals and backups in the game
        // folder's `.sa-mod-manager`. A package zipped from a whole game folder
        // carries one, and a root copied to the game root deployed it over
        // the manager's own: the profile being run was replaced, and a
        // `journals/` copy would overwrite the journal its cleanup needs.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-state-destination-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let source = game_root.join("source");
        let state = game_root.join(".sa-mod-manager");
        let backup_root = state.join("backups").join("tx");
        let journal_path = state.join("journals").join("tx.journal");
        for relative in SAMPLE_WRITE_DIRECTORIES
        {
            fs::create_dir_all(game_root.join(relative)).fixture("create fixture");
        }
        fs::write(source.join("scripts").join("mod.asi"), "asi").fixture("the mod's file");
        fs::write(source.join(".SA-Mod-Manager").join("profiles").join("default.json"), "{}").fixture("a stray state file");
        fs::write(state.join("profiles").join("default.json"), "the user's profile").fixture("the manager's profile");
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

        apply_copy_tree_with_journal(&source, &game_root, &mut context).fixture("deploy");
        drop(journal);

        assert_eq!(fs::read_to_string(game_root.join("scripts").join("mod.asi")).fixture("the mod deploys"), "asi");
        assert_eq!(
            fs::read_to_string(state.join("profiles").join("default.json")).fixture("read the manager's profile"),
            "the user's profile",
            "the manager's state is untouched"
        );
        let recorded = fs::read_to_string(&journal_path).fixture("read the journal");
        assert!(recorded.contains("blocked_state="), "the held-back file is recorded: {recorded}");
        remove_fixture_tree(&game_root);
    }

