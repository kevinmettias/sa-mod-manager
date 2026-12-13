
    #[test]
    fn a_run_that_was_never_rolled_back_keeps_its_journal_and_backups()
    {
        // Only a run the UI recorded as pending was protected. A run prepared
        // from the command line, or one whose cleanup failed, has no such
        // record, so once newer transactions pushed it past `keep` gc pruned
        // its journal and the backups of the game files it overwrote, and it
        // could never be cleaned up. The deploy history says which runs were
        // prepared and never rolled back.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-applied-run-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        for txid in a_run_that_was_never_rolled_back_keeps_its_journal_and_backups_cases()
        {
            fs::create_dir_all(state.join("journals")).fixture("create fixture");
            fs::create_dir_all(state.join("backups").join(txid)).fixture("create fixture");
            let journal = state.join("journals").join(format!("{txid}.journal"));
            fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
            fs::write(state.join("backups").join(txid).join("original.dat"), b"original")
                .fixture("write backup");
            crate::planning::record_deploy_event(&root, "prepared", "p", &journal).fixture("record prepare");
        }
        // run-b was cleaned up; run-a is still in the game folder.
        crate::planning::record_deploy_event(
            &root,
            "rolled-back",
            "",
            &state.join("journals").join("run-b.journal"),
        )
        .fixture("record rollback");

        let report = collect_gc(&root, 0).fixture("collect");

        assert!(
            !report.journals.iter().any(|path| path.ends_with("run-a.journal")),
            "the applied run keeps its journal: {:?}",
            report.journals
        );
        assert!(
            !report.backups.iter().any(|path| path.ends_with("run-a")),
            "the applied run keeps its backups: {:?}",
            report.backups
        );
        // The history folds a journal's case; the file keeps its own.
        assert!(
            !report.journals.iter().any(|path| path.ends_with("Run-C.journal")),
            "an applied run is matched whatever the case of its file: {:?}",
            report.journals
        );
        assert!(
            report.journals.iter().any(|path| path.ends_with("run-b.journal")),
            "a cleaned-up run is still pruned: {:?}",
            report.journals
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_run_that_was_never_rolled_back_keeps_its_journal_and_backups`, declared apart from the logic that reads them.
    fn a_run_that_was_never_rolled_back_keeps_its_journal_and_backups_cases() -> Vec<&'static str>
    {
        return vec!["run-a", "run-b", "Run-C"];
    }

    #[test]
    fn the_backups_of_a_transaction_awaiting_recovery_are_kept()
    {
        // A pending run or an interrupted install keeps its journal, but the
        // size and age caps chose backups without checking protection: the
        // originals were trashed (or deleted with --permanent) and recovery
        // then failed with "missing backup", leaving the folder modded.
        for (marker, contents) in the_backups_of_a_transaction_awaiting_recovery_are_kept_cases()
        {
            let root = env::temp_dir().join(format!(
                "sa-mod-manager-gc-protect-backups-{}-{}-{}",
                std::process::id(),
                unix_now(),
                marker.len()
            ));
            let state = state_directory(&root);
            fs::create_dir_all(state.join("journals")).fixture("create fixture");
            fs::create_dir_all(state.join("backups").join("active")).fixture("create fixture");
            fs::write(state.join("journals").join("active.journal"), "version=1\n")
                .fixture("write fixture");
            fs::write(state.join("backups").join("active").join("original.dat"), b"original")
                .fixture("write fixture");
            let marker_path = state.join(marker);
            fs::create_dir_all(marker_path.parent().fixture("parent")).fixture("create fixture");
            fs::write(&marker_path, contents).fixture("write marker");

            for options in [
                GcOptions {
                    keep: SAMPLE_KEEP_TWENTY,
                    max_bytes: Some(0),
                    max_age_days: None,
                    trash_retention_days: SAMPLE_TRASH_RETENTION_DAYS,
                    trash: true,
                    dry_run: true,
                },
                GcOptions {
                    keep: SAMPLE_KEEP_TWENTY,
                    max_bytes: None,
                    max_age_days: Some(0),
                    trash_retention_days: SAMPLE_TRASH_RETENTION_DAYS,
                    trash: true,
                    dry_run: true,
                },
            ]
            {
                let report = collect_gc_with(&root, &options).fixture("collect");
                assert!(
                    !report.backups.iter().any(|path| path.ends_with("active")),
                    "{marker}: the protected transaction keeps its backups: {:?}",
                    report.backups
                );
            }
            fs::remove_dir_all(&root).fixture("remove fixture");
        }
    }



    /// Cases for `the_backups_of_a_transaction_awaiting_recovery_are_kept`, declared apart from the logic that reads them.
    fn the_backups_of_a_transaction_awaiting_recovery_are_kept_cases() -> Vec<(&'static str, &'static str)>
    {
        return vec![ ("pending-runs/active.pending", "journal=/g/.sa-mod-manager/journals/active.journal\n"), ("install.lock", "version=1\ntxid=active\n"),];
    }
    #[test]
    fn a_permanent_install_keeps_its_journal_and_backups_until_it_is_rolled_back()
    {
        // `install --permanent` leaves its files in the game folder; its
        // journal and backups are how `rollback <journal>` takes them out
        // again. gc ranked them with every run and edit, and each cleanup-run
        // prunes, so twenty later transactions took the originals the install
        // had overwritten. A package can be named like a run (`run-fast`), so
        // a journal's header, not its name, says it records an install.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-permanent-install-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("journals")).fixture("create fixture");
        for txid in a_permanent_install_keeps_its_journal_and_backups_until_it_is_rolled_back_cases()
        {
            fs::create_dir_all(state.join("backups").join(txid)).fixture("create fixture");
            fs::write(state.join("backups").join(txid).join("original.dat"), b"original")
                .fixture("write backup");
            let package = txid.rsplit_once('-').fixture("package id").0;
            fs::write(
                state.join("journals").join(format!("{txid}.journal")),
                format!(
                    "version=1\ndirs=journaled\ntxid={txid}\npackage_id={package}\npackage=C:/mods/{package}.zip\nprofile=default\ncreated_unix=1\n"
                ),
            )
            .fixture("write journal");
        }
        fs::write(
            state.join("journals").join("manual-modloader-prune-3.journal"),
            "version=1\ndirs=journaled\ntxid=manual-modloader-prune-3\nmode=manual-edit\n",
        )
        .fixture("write journal");
        // gravity was uninstalled: its rollback is in the deploy history.
        crate::planning::record_deploy_event(
            &root,
            "rolled-back",
            "",
            &state.join("journals").join("gravity-2.journal"),
        )
        .fixture("record rollback");

        let report = collect_gc(&root, 0).fixture("collect");

        assert!(
            !report.journals.iter().any(|path| path.ends_with("run-fast-1.journal")),
            "the install still in the game folder keeps its journal: {:?}",
            report.journals
        );
        assert!(
            !report.backups.iter().any(|path| path.ends_with("run-fast-1")),
            "and the originals it overwrote: {:?}",
            report.backups
        );
        assert!(
            report.journals.iter().any(|path| path.ends_with("gravity-2.journal")),
            "a rolled-back install is pruned like any transaction: {:?}",
            report.journals
        );
        assert!(
            report.journals.iter().any(|path| path.ends_with("manual-modloader-prune-3.journal")),
            "an edit's journal is history, pruned as before: {:?}",
            report.journals
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_permanent_install_keeps_its_journal_and_backups_until_it_is_rolled_back`, declared apart from the logic that reads them.
    fn a_permanent_install_keeps_its_journal_and_backups_until_it_is_rolled_back_cases() -> Vec<&'static str>
    {
        return vec!["run-fast-1", "gravity-2"];
    }
        /// Make a file or folder look two days old.
    fn backdate_file_time(path: &Path)
    {
        #[cfg(windows)]
        use std::os::windows::fs::OpenOptionsExt;
        let mut options = fs::File::options();
        #[cfg(windows)]
        {
            // FILE_WRITE_ATTRIBUTES, with backup semantics so a folder opens.
            options
                .access_mode(WIN32_GENERIC_READ)
                .custom_flags(WIN32_FLAG_BACKUP_SEMANTICS);
        }
        #[cfg(not(windows))]
        {
            options.read(true);
        }
        options
            .open(path)
            .fixture("open for backdating")
            .set_modified(SystemTime::now() - Duration::from_secs(SAMPLE_TWO_DAYS_SECS))
            .fixture("backdate");
    }
