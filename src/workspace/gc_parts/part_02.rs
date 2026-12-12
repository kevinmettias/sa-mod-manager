
/// Find `*.staging-*` debris files under the manager state, outside the
/// `skip` folders. Directory entries are walked without following links, so a
/// junction cannot pull the sweep out of the state tree.
/// Record the revisions named by a journal file's `journal=` lines.
fn protect_journal_entries(text: &str, protected: &mut BTreeSet<String>)
{
    for line in text.lines()
    {
        let Some(value) = line.strip_prefix("journal=") else {
            continue;
        };
        let Some(stem) = Path::new(value).file_stem().and_then(OsStr::to_str) else {
            continue;
        };
        protected.insert(stem.to_string());
    }
}

fn remove_path(path: &Path) -> Result<(), AppError>
{
    if path.is_dir()
    {
        return fs::remove_dir_all(path)
            .with_context(|| format!("remove {}", path.display()));
    }
    return fs::remove_file(path).with_context(|| format!("remove {}", path.display()));
}

/// The disk a backup set takes, counting each file's size shared out across
/// its hard links. Identical originals are hardlinked through the backup
/// store, so two runs' backups of one file take its size once: counting
/// every link at full size made the size cap remove backups to free space
/// they share with others and never free. The shares of all of a file's
/// links add up to its size, so the backups' total stays the real total.
fn backup_storage_share(path: &Path) -> u64
{
    return collect_files_recursive(path)
        .map(|files| {
            files
                .iter()
                .filter_map(|file| {
                    let size = fs::metadata(file).ok()?.len();
                    let links = super::cow::link_count(file).unwrap_or(1).max(1);
                    return Some(size / links);
                })
                .sum()
        })
        .unwrap_or(0);
}

/// Entries of the manager's tmp/ older than the transient window. Every one is
/// scratch its command removes when it finishes; one still there afterwards
/// was left by a process that was killed. Their names carry the owning
/// process id (`unpacked-<pid>-<n>`, `vfs-launch-<pid>-<time>`), and one whose
/// process still runs is in use (a long VFS session mounts its staging).
fn collect_stale_scratch(directory: &Path, age: Duration, report: &mut GcReport)
{
    let Ok(entries) = fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten()
    {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let owner = name
            .split(['-', '.'])
            .find_map(|token| token.parse::<u32>().ok());
        if owner.is_some_and(super::transaction::process_is_alive) || !is_older_than(&path, age)
        {
            continue;
        }
        report.freed_bytes += path_size(&path);
        report.staging.push(path);
    }
}

fn collect_stale_staging_files(
    directory: &Path,
    skip: &[PathBuf],
    age: Duration,
    report: &mut GcReport,
)
{
    let Ok(entries) = fs::read_dir(directory)
    else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let Ok(file_type) = entry.file_type()
        else
        {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir()
        {
            if !skip.contains(&path)
            {
                collect_stale_staging_files(&path, skip, age, report);
            }
            continue;
        }
        if !file_type.is_file()
        {
            continue;
        }
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        if entry.file_name().to_string_lossy().contains(".staging-")
            && is_older_than(&path, age)
        {
            report.freed_bytes += path_size(&path);
            report.staging.push(path);
        }
    }
}

fn is_older_than(path: &Path, age: Duration) -> bool
{
    let Ok(modified) = fs::metadata(path).and_then(|metadata| metadata.modified()) else {
        return false;
    };
    let Ok(elapsed) = SystemTime::now().duration_since(modified) else {
        return false;
    };
    return elapsed >= age;
}

fn path_size(path: &Path) -> u64
{
    return if path.is_file() {
        fs::metadata(path).map(|metadata| metadata.len()).unwrap_or(0)
    } else {
        collect_files_recursive(path)
            .map(|files| {
                files
                    .iter()
                    .filter_map(|file| fs::metadata(file).ok())
                    .map(|metadata| metadata.len())
                    .sum()
            })
            .unwrap_or(0)
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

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
        for (age, txid) in [(SAMPLE_OLD_AGE_DAYS, "old"), (SAMPLE_MIDDLE_AGE_DAYS, "middle"), (SAMPLE_NEW_AGE_DAYS, "new")]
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
        for txid in ["a-old", "b-middle", "c-new"]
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
        for txid in ["a", "b"]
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
        for txid in ["a", "b"]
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
        backdate(&debris);
        backdate(&folder);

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
        for folder in [&abandoned, &running]
        {
            fs::create_dir_all(folder).fixture("create scratch");
            let file = folder.join("payload.bin");
            fs::write(&file, b"unpacked").fixture("write scratch");
            backdate(&file);
            backdate(folder);
        }

        let report = run_gc_with(&root, &GcOptions::default()).fixture("gc completes");

        assert!(report.staging.contains(&abandoned), "{:?}", report.staging);
        assert!(!abandoned.exists(), "the abandoned scratch is collected");
        assert!(running.exists(), "scratch a running process owns is kept");
        fs::remove_dir_all(&root).fixture("remove fixture");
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
        backdate(&debris);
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
        for (id, swap_finished) in [("done", true), ("crashed", false)]
        {
            let replaced = library.join(id).join(format!(".replaced-source-{id}-1"));
            fs::create_dir_all(&replaced).fixture("create fixture");
            fs::write(replaced.join("mod.asi"), b"files").fixture("write fixture");
            backdate(&replaced);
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
        backdate(&staged);

        let report = collect_gc(&root, DEFAULT_GC_KEEP).fixture("collect");

        assert!(
            report.orphan_sources.iter().any(|path| path.ends_with(".pending-version-m-1")),
            "the interrupted restore's staging is swept: {:?}",
            report.orphan_sources
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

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
        for txid in ["run-a", "run-b", "Run-C"]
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

    #[test]
    fn the_backups_of_a_transaction_awaiting_recovery_are_kept()
    {
        // A pending run or an interrupted install keeps its journal, but the
        // size and age caps chose backups without checking protection: the
        // originals were trashed (or deleted with --permanent) and recovery
        // then failed with "missing backup", leaving the folder modded.
        for (marker, contents) in [
            ("pending-runs/active.pending", "journal=/g/.sa-mod-manager/journals/active.journal\n"),
            ("install.lock", "version=1\ntxid=active\n"),
        ]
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
        for txid in ["run-fast-1", "gravity-2"]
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

        /// Make a file or folder look two days old.
    fn backdate(path: &Path)
    {
        let mut options = fs::File::options();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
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
}
