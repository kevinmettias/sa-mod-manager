    /// Fixture values: the GC report under judgment is what these name.
    const SAMPLE_OLD_AGE_DAYS: u64 = 30;
    const SAMPLE_MIDDLE_AGE_DAYS: u64 = 20;
    const SAMPLE_NEW_AGE_DAYS: u64 = 10;
    const SAMPLE_JOURNAL_KEEP: usize = 2;
    const SAMPLE_STAMP_AGE_SECS: u64 = 60;
    const SAMPLE_FILE_BYTES: usize = 64;
    const SAMPLE_KEEP: usize = 10;
    const SAMPLE_MAX_BYTES: u64 = 100;
    const SAMPLE_TWO_DAYS_SECS: u64 = 2 * SECONDS_PER_DAY;
    const WIN32_GENERIC_READ: u32 = 0x100;
    const WIN32_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const SAMPLE_KEEP_TWENTY: usize = 20;
    const SAMPLE_TRASH_RETENTION_DAYS: u64 = 7;


    #[test]
    fn keeps_newest_transactions_and_moves_older_to_trash()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let journals = state.join("journals");
        let backups = state.join("backups");
        fs::create_dir_all(&journals).fixture("create fixture");
        fs::create_dir_all(&backups).fixture("create fixture");
        for (age, txid) in keeps_newest_transactions_and_moves_older_to_trash_cases()
        {
            let journal = journals.join(format!("{txid}.journal"));
            fs::write(&journal, "version=1\n").fixture("write fixture");
            fs::File::options()
                .write(true)
                .open(&journal)
                .fixture("open fixture")
                .set_modified(
                    SystemTime::now() - Duration::from_secs(age),
                )
                .fixture("set fixture mtime");
            fs::create_dir_all(backups.join(txid)).fixture("create fixture");
            fs::write(backups.join(txid).join("file.bin"), b"data").fixture("write fixture");
        }

        let report = collect_gc(&root, 1).fixture("collect");
        assert_eq!(report.journals.len(), SAMPLE_JOURNAL_KEEP, "only the newest is kept");

        let applied = run_gc(&root, 1, DryRun::Apply).fixture("run gc");
        assert!(journals.join("new.journal").exists());
        assert!(!journals.join("old.journal").exists());
        assert!(backups.join("new").exists());
        assert!(!backups.join("old").exists());
        assert!(!applied.trash_batches.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }



    /// Cases for `keeps_newest_transactions_and_moves_older_to_trash`, declared apart from the logic that reads them.
    fn keeps_newest_transactions_and_moves_older_to_trash_cases() -> Vec<(u64, &'static str)>
    {
        return vec![(SAMPLE_OLD_AGE_DAYS, "old"), (SAMPLE_MIDDLE_AGE_DAYS, "middle"), (SAMPLE_NEW_AGE_DAYS, "new")];
    }
    #[test]
    fn equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-ties-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let journals = state.join("journals");
        fs::create_dir_all(&journals).fixture("create fixture");
        let stamp = SystemTime::now() - Duration::from_secs(SAMPLE_STAMP_AGE_SECS);
        for txid in equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak_cases()
        {
            let path = journals.join(format!("{txid}.journal"));
            fs::write(&path, "version=1\n").fixture("write fixture");
            fs::File::options()
                .write(true)
                .open(&path)
                .fixture("open fixture")
                .set_modified(stamp)
                .fixture("set fixture mtime");
        }
        let report = collect_gc(&root, 1).fixture("collect");
        assert_eq!(report.journals.len(), SAMPLE_JOURNAL_KEEP);
        assert!(
            !report.journals.iter().any(|path| path.ends_with("c-new.journal")),
            "the lexicographically latest txid is kept: {:?}",
            report.journals
        );
        assert!(
            report.journals.iter().any(|path| path.ends_with("a-old.journal")),
            "{:?}",
            report.journals
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak`, declared apart from the logic that reads them.
    fn equal_timestamps_use_the_transaction_id_as_a_deterministic_tiebreak_cases() -> Vec<&'static str>
    {
        return vec!["a-old", "b-middle", "c-new"];
    }

    #[test]
    fn size_cap_removes_oldest_remaining_backups()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-size-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("journals")).fixture("create fixture");
        for txid in size_cap_removes_oldest_remaining_backups_cases()
        {
            fs::write(state.join("journals").join(format!("{txid}.journal")), "version=1\n")
                .fixture("write fixture");
            let backup = state.join("backups").join(txid);
            fs::create_dir_all(&backup).fixture("create fixture");
            fs::write(backup.join("file.bin"), vec![0u8; SAMPLE_FILE_BYTES]).fixture("write fixture");
        }
        let options = GcOptions {
            keep: SAMPLE_KEEP,
            max_bytes: Some(SAMPLE_MAX_BYTES),
            ..Default::default()
        };
        let report = collect_gc_with(&root, &options).fixture("collect");
        assert_eq!(report.backups.len(), 1);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }



    /// Cases for `size_cap_removes_oldest_remaining_backups`, declared apart from the logic that reads them.
    fn size_cap_removes_oldest_remaining_backups_cases() -> Vec<&'static str>
    {
        return vec!["a", "b"];
    }
    #[test]
    fn size_cap_counts_a_hardlinked_backup_once()
    {
        // Identical originals are hardlinked, so two runs' backups of one
        // file take its size once on disk. The cap added each link at full
        // size, so it trashed an older backup set (still needed to roll its
        // run back) to free space it never freed.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-size-linked-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("journals")).fixture("create fixture");
        for txid in size_cap_counts_a_hardlinked_backup_once_cases()
        {
            fs::write(state.join("journals").join(format!("{txid}.journal")), "version=1\n")
                .fixture("write fixture");
            fs::create_dir_all(state.join("backups").join(txid)).fixture("create fixture");
        }
        let first = state.join("backups").join("a").join("file.bin");
        fs::write(&first, vec![0u8; SAMPLE_FILE_BYTES]).fixture("write fixture");
        fs::hard_link(&first, state.join("backups").join("b").join("file.bin")).fixture("link fixture");
        let options = GcOptions {
            keep: SAMPLE_KEEP,
            max_bytes: Some(SAMPLE_MAX_BYTES),
            ..Default::default()
        };

        let report = collect_gc_with(&root, &options).fixture("collect");

        assert!(report.backups.is_empty(), "64 bytes on disk is under the cap: {:?}", report.backups);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `size_cap_counts_a_hardlinked_backup_once`, declared apart from the logic that reads them.
    fn size_cap_counts_a_hardlinked_backup_once_cases() -> Vec<&'static str>
    {
        return vec!["a", "b"];
    }
    #[test]
    fn collects_only_old_atomic_staging_files()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-debris-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        let profiles = state.join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        let stale = profiles.join("p.json.staging-1-0");
        let fresh = profiles.join("q.json.staging-2-0");
        fs::write(&stale, b"partial").fixture("write stale");
        fs::write(&fresh, b"live").fixture("write fresh");
        fs::File::options()
            .write(true)
            .open(&stale)
            .fixture("open stale")
            .set_modified(SystemTime::now() - Duration::from_secs(SAMPLE_TWO_DAYS_SECS))
            .fixture("age stale");
        let report = collect_gc(&root, DEFAULT_GC_KEEP).fixture("collect");
        assert!(
            report.staging.iter().any(|path| path == &stale),
            "old debris is collected"
        );
        assert!(
            !report.staging.iter().any(|path| path == &fresh),
            "a fresh staging file may belong to a live writer"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

#[test]
    fn debris_inside_a_stale_staging_folder_is_collected_with_the_folder()
    {
        // The debris walk also descended into staging/, so a stale folder and
        // a stale `*.staging-*` file inside it were both listed. Trashing the
        // folder moved the file with it, the file's own move then failed, and
        // gc stopped half-way with a batch recording a file it never moved.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-staging-nested-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let folder = state_directory(&root).join("staging").join("old-import");
        fs::create_dir_all(&folder).fixture("create fixture");
        let debris = folder.join("x.json.staging-1-0");
        fs::write(&debris, b"partial").fixture("write fixture");
        backdate_file_time(&debris);
        backdate_file_time(&folder);

        let report = run_gc_with(&root, &GcOptions::default()).fixture("gc completes");

        assert_eq!(report.staging, vec![folder.clone()]);
        assert!(!folder.exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn scratch_a_killed_command_left_is_collected_but_a_running_ones_is_kept()
    {
        // Commands keep scratch under the manager's tmp/ while they work (an
        // unpacked package under analysis, a VFS launch's staging) and remove
        // it when they finish. One killed meanwhile left it there for good:
        // gc swept staging/ but never tmp/, and an unpacked package can be
        // gigabytes.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-scratch-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let tmp = state_directory(&root).join("tmp");
        let abandoned = tmp.join("unpacked-4294967294-0");
        let running = tmp.join(format!("vfs-launch-{}-1", std::process::id()));
        for folder in scratch_folders(&abandoned, &running)
        {
            fs::create_dir_all(folder).fixture("create scratch");
            let file = folder.join("payload.bin");
            fs::write(&file, b"unpacked").fixture("write scratch");
            backdate_file_time(&file);
            backdate_file_time(folder);
        }

        let report = run_gc_with(&root, &GcOptions::default()).fixture("gc completes");

        assert!(report.staging.contains(&abandoned), "{:?}", report.staging);
        assert!(!abandoned.exists(), "the abandoned scratch is collected");
        assert!(running.exists(), "scratch a running process owns is kept");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

/// How many scratch folders the fixture creates.
const SCRATCH_FOLDER_COUNT: usize = 2;

/// The scratch folders the fixture creates: one abandoned, one running.
fn scratch_folders<'a>(
    abandoned: &'a Path,
    running: &'a Path,
) -> [&'a Path; SCRATCH_FOLDER_COUNT]
{
    return [abandoned, running];
}

    #[test]
    fn trashed_debris_is_not_collected_again()
    {
        // Debris already in trash/ still matched `*.staging-*` and was old, so
        // every gc moved it into a fresh batch: it never expired, and the
        // batch it left could no longer restore it.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-staging-trash-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let profiles = state_directory(&root).join("profiles");
        fs::create_dir_all(&profiles).fixture("create fixture");
        let debris = profiles.join("p.json.staging-1-0");
        fs::write(&debris, b"partial").fixture("write fixture");
        backdate_file_time(&debris);
        let first = run_gc_with(&root, &GcOptions::default()).fixture("first gc");
        assert_eq!(first.staging, vec![debris]);

        let second = run_gc_with(&root, &GcOptions::default()).fixture("second gc");

        assert!(second.staging.is_empty(), "{:?}", second.staging);
        assert!(second.trash_batches.is_empty(), "{:?}", second.trash_batches);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn pending_runs_are_protected()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-protect-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let state = state_directory(&root);
        fs::create_dir_all(state.join("journals")).fixture("create fixture");
        fs::create_dir_all(state.join("pending-runs")).fixture("create fixture");
        fs::write(state.join("journals").join("active.journal"), "version=1\n")
            .fixture("write fixture");
        fs::write(
            state.join("pending-runs").join("active.pending"),
            "journal=/game/.sa-mod-manager/journals/active.journal\n",
        )
        .fixture("write fixture");
        let report = collect_gc(&root, 0).fixture("collect");
        assert!(!report.journals.iter().any(|path| path.ends_with("active.journal")));
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    #[test]
    fn a_replaced_source_is_kept_while_it_is_the_only_copy_of_the_mod()
    {
        // A library swap renames the current source aside, then renames the
        // new one into place. Interrupted between the two, the mod has no
        // `source` and its files are only in `.replaced-source-*`; gc swept
        // that folder as swap debris once it was a day old, so the mod's only
        // library copy went to the trash and then expired.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-replaced-source-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let library = state_directory(&root).join("library");
        for (id, swap_finished) in a_replaced_source_is_kept_while_it_is_the_only_copy_of_the_mod_cases()
        {
            let replaced = library.join(id).join(format!(".replaced-source-{id}-1"));
            fs::create_dir_all(&replaced).fixture("create fixture");
            fs::write(replaced.join("mod.asi"), b"files").fixture("write fixture");
            backdate_file_time(&replaced);
            if swap_finished
            {
                fs::create_dir_all(library.join(id).join("source")).fixture("create fixture");
            }
        }

        let report = collect_gc(&root, DEFAULT_GC_KEEP).fixture("collect");

        assert!(
            report.orphan_sources.iter().any(|path| path.ends_with(".replaced-source-done-1")),
            "a finished swap's leftover is swept: {:?}",
            report.orphan_sources
        );
        assert!(
            !report.orphan_sources.iter().any(|path| path.ends_with(".replaced-source-crashed-1")),
            "the only copy of a mod is kept: {:?}",
            report.orphan_sources
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }


    /// Cases for `a_replaced_source_is_kept_while_it_is_the_only_copy_of_the_mod`, declared apart from the logic that reads them.
    fn a_replaced_source_is_kept_while_it_is_the_only_copy_of_the_mod_cases() -> Vec<(&'static str, bool)>
    {
        return vec![("done", true), ("crashed", false)];
    }
    #[test]
    fn an_interrupted_version_restore_leaves_no_copy_behind()
    {
        // Restoring a captured version stages its files in
        // `.pending-version-*` beside the mod's source. gc swept the import's
        // `.pending-source-*` staging but not that one, so an interrupted
        // restore kept a whole copy of the mod in the library for good.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-gc-pending-version-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let library = state_directory(&root).join("library").join("m");
        fs::create_dir_all(library.join("source")).fixture("create fixture");
        let staged = library.join(".pending-version-m-1");
        fs::create_dir_all(&staged).fixture("create fixture");
        fs::write(staged.join("mod.asi"), b"files").fixture("write fixture");
        backdate_file_time(&staged);

        let report = collect_gc(&root, DEFAULT_GC_KEEP).fixture("collect");

        assert!(
            report.orphan_sources.iter().any(|path| path.ends_with(".pending-version-m-1")),
            "the interrupted restore's staging is swept: {:?}",
            report.orphan_sources
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
