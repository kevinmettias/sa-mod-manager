    #[cfg(windows)]
    #[test]
    fn a_file_a_scanner_holds_for_a_moment_is_still_removed()
    {
        // An antivirus scanner or indexer can hold a file without delete
        // sharing for a moment, and Windows refuses to delete it until it
        // lets go. Cleanup removed each file the run added once and failed
        // whole, leaving the game folder modded until it was run again.
        use std::os::windows::fs::OpenOptionsExt;
        let game_root = test_root("rollback_held_new_file");
        let created = game_root.join("scripts").join("plugin.asi");
        write_file(&created, "modded");
        let journal = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        write_journal(&journal, &[new_line(&created)]);
        let scanner = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&created)
            .fixture("a scanner opens the file");
        let released = std::thread::spawn(move || {
            // literal: allow: the fixture value is the specimen under judgment
            std::thread::sleep(std::time::Duration::from_millis(150)); // flakiness: allow: the sleep makes the file's modification time differ; the assertion reads that timestamp, not a fixed delay
            drop(scanner);
        });

        let rolled = rollback_journal(&journal, &game_root);
        released.join().fixture("the scanner lets go");

        rolled.fixture("clean up once the scanner lets go");
        assert!(!created.exists(), "the run's file is removed");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    fn new_line(dest: &Path) -> String
    {
        return format!("new={}", escape_value(&dest.display().to_string()));
    }

    #[test]
    fn cleaning_up_a_run_already_rolled_back_records_it_as_rolled_back()
    {
        // A cleanup marks its journal rolled back and then records the
        // rollback in the deploy history. When that record could not be
        // written (it is only warned about) or the process ended between the
        // two, the history said the run was still applied: installs, adopt,
        // baselines and state restores refused with "clean it up with
        // `cleanup-run`", and `cleanup-run` returned at once on the marked
        // journal, so nothing could ever clear it.
        let game_root = test_root("rollback_records_marked_journal");
        let journal = game_root.join(".sa-mod-manager").join("journals").join("run-p-7.journal");
        write_journal(&journal, &["rolled_back=7".to_string()]);
        crate::planning::record_deploy_event(&game_root, "prepared", "p", &journal)
            .fixture("the run was recorded as prepared");
        assert_eq!(
            crate::planning::deploy_history::applied_runs(&game_root),
            vec!["run-p-7".to_string()],
            "the history still holds the run as applied"
        );

        rollback_journal(&journal, &game_root).fixture("clean up again");

        assert!(
            crate::planning::deploy_history::applied_runs(&game_root).is_empty(),
            "the run is no longer applied"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }


    fn backup_line(dest: &Path, backup: &Path) -> String
    {
        return format!(
            "backup={}|{}|{}",
            escape_value(&dest.display().to_string()),
            escape_value(&backup.display().to_string()),
            file_hash(backup).fixture("the test fixture is created before this assertion reads it")
        );
    }

    fn copy_line(source: &Path, dest: &Path) -> String
    {
        return format!(
            "copy={}|{}|{}",
            escape_value(&source.display().to_string()),
            escape_value(&dest.display().to_string()),
            file_hash(dest).fixture("the test fixture is created before this assertion reads it")
        );
    }

    fn write_journal(path: &Path, lines: &[String])
    {
        let mut text = "version=1\nmode=ephemeral-run\n".to_string();
        for line in lines
        {
            text.push_str(line);
            text.push('\n');
        }
        write_file(path, &text);
    }

    fn write_file(path: &Path, text: &str)
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
        }
        fs::write(path, text).fixture("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(root.join(".sa-mod-manager").join("journals")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(root.join(".sa-mod-manager").join("backups")).fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
