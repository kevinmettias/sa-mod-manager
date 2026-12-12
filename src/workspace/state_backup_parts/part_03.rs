
fn game_root_key(game_root: &Path) -> String
{
    let canonical = game_root
        .canonicalize()
        .unwrap_or_else(|_| game_root.to_path_buf());
    let hash = sha256_bytes(
        canonical
            .to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
            .as_bytes(),
    );
    return hash
        .trim_start_matches("sha256:")
        .chars()
        .take(EVIDENCE_SAMPLE_LIMIT)
        .collect();
}

fn object_store(target: StateBackupTarget<'_>) -> super::ContentStore
{
    return super::ContentStore::with_hex_names(scope_root(target).join("objects"));
}

fn write_manifest(
    directory: &Path,
    manifest: &StateBackupManifest,
) -> Result<(), AppError>
{
    let text = serde_json::to_string_pretty(manifest)
        .map_err(|err| AppError::Tool(format!("serialize state backup manifest: {err}")))?;
    write_text_atomic(&directory.join("manifest.json"), &format!("{text}\n"))?;
    return Ok(());
}

fn latest_complete_manifest(
    target: StateBackupTarget<'_>,
) -> Result<Option<StateBackupManifest>, AppError>
{
    let mut latest: Option<StateBackupManifest> = None;
    for entry in list_state_backups(target)?
    {
        if entry.in_progress || entry.error.is_some()
        {
            continue;
        }
        let snapshot_directory_value_2 = snapshot_directory(target, &entry.id);
        if let Ok(manifest) = read_manifest(&snapshot_directory_value_2)
            && latest.as_ref().map(|current| manifest.id > current.id).unwrap_or(true)
        {
            latest = Some(manifest);
        }
    }
    return Ok(latest);
}

fn snapshot_directory(target: StateBackupTarget<'_>, id: &str) -> PathBuf
{
    return scope_root(target).join(id);
}

fn entry_from_manifest(manifest: &StateBackupManifest) -> StateBackupEntry
{
    return StateBackupEntry {
        id: manifest.id.clone(),
        scope: manifest.scope.clone(),
        game_root: manifest.game_root.clone(),
        reason: manifest.reason.clone(),
        created_unix: manifest.created_unix,
        trigger: manifest.trigger.clone(),
        in_progress: manifest.in_progress,
        files: manifest.files.len(),
        bytes: manifest.files.iter().map(|file| file.size).sum(),
        digest: Some(manifest.digest.clone()).filter(|digest| !digest.is_empty()),
        error: None,
    };
}

fn aggregate_digest(files: &[PlannedFile]) -> String
{
    let mut lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}|{}|{}", file.scope, file.path, file.sha256))
        .collect();
    lines.sort();
    return sha256_bytes(lines.join("\n").as_bytes());
}

fn snapshot_id() -> String
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = SNAPSHOT_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!("{:020}-{}-{sequence:03}", nanos, std::process::id());
}

fn scope_key(target: StateBackupTarget<'_>) -> &'static str
{
    return match target
    {
        StateBackupTarget::Game(_) => "game",
        StateBackupTarget::Global => "global",
    };
}

fn game_root_string(target: StateBackupTarget<'_>) -> Option<String>
{
    return match target
    {
        StateBackupTarget::Game(game_root) => {
            Some(game_root.display().to_string())
        }
        StateBackupTarget::Global => None,
    };
}

fn gc_objects(target: StateBackupTarget<'_>) -> Result<(), AppError>
{
    let root = scope_root(target);
    let mut referenced: BTreeSet<String> = BTreeSet::new();
    if let Ok(entries) = fs::read_dir(&root)
    {
        for entry in entries.flatten()
        {
            if !entry.path().is_dir()
            {
                continue;
            }
            collect_referenced_hashes(&entry.path(), &mut referenced);
        }
    }
    let objects = root.join("objects");
    let Ok(entries) = fs::read_dir(&objects) else {
        return Ok(());
    };
    for entry in entries.flatten()
    {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if !referenced.contains(&name)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
    return Ok(());
}

struct RestoreGuard;

impl RestoreGuard
{
    fn new() -> Self
    {
        // atomic-ordering: allow: the flag only suppresses an advisory automatic snapshot; a stale read costs one skipped snapshot, never data
        RESTORING.store(true, Ordering::Relaxed);
        return Self;
    }
}

impl Drop for RestoreGuard
{
    fn drop(&mut self)
    {
        // atomic-ordering: allow: the flag only suppresses an advisory automatic snapshot; a stale read costs one skipped snapshot, never data
        RESTORING.store(false, Ordering::Relaxed);
    }
}

/// Add the object hashes a backup manifest references.
fn collect_referenced_hashes(directory: &Path, referenced: &mut BTreeSet<String>)
{
    let Ok(manifest) = read_manifest(directory) else {
        return;
    };
    for file in manifest.files
    {
        referenced.insert(
            file.sha256
                .trim_start_matches("sha256:")
                .to_ascii_lowercase(),
        );
    }
}

fn read_manifest(directory: &Path) -> Result<StateBackupManifest, AppError>
{
    let path = directory.join("manifest.json");
    let text = read_capped(&path, MANIFEST_MAX_BYTES)
        .with_context(|| format!("read state backup manifest {}", path.display()))?;
    let manifest: StateBackupManifest = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!(
            "invalid state backup manifest {}: {err}",
            path.display()
        ))
    })?;
    if manifest.version != MANIFEST_VERSION
    {
        return Err(AppError::Usage(format!(
            "state backup {} uses unsupported version {}",
            path.display(),
            manifest.version
        )));
    }
    return Ok(manifest);
}

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the state backup under judgment is what these name.
    const SAMPLE_FILE_BYTES: usize = 1024;
    const SAMPLE_FILLER: u8 = 9;
    const SAMPLE_MIN_FILES: usize = 2;

    #[test]
    fn snapshot_excludes_large_content_and_restores_control_files()
    {
        test_backup_root();
        let root = fixture("restore");
        let backup = create_state_backup(
            StateBackupTarget::Game(&root),
            "test",
            "manual",
        )
        .fixture("create");
        assert!(backup.files >= SAMPLE_MIN_FILES);
        assert!(!fs::read_to_string(
            snapshot_directory(StateBackupTarget::Game(&root), &backup.id)
                .join("manifest.json")
        )
        .fixture("read manifest")
        .contains("library"));
        fs::write(root.join(".sa-mod-manager").join("profiles").join("p.json"), b"two")
            .fixture("mutate");
        fs::write(root.join(".sa-mod-manager").join("profiles").join("new.json"), b"new")
            .fixture("add");
        let report = restore_state_backup(StateBackupTarget::Game(&root), &backup.id)
            .fixture("restore");
        assert_eq!(report.restored, backup.files);
        assert_eq!(
            fs::read(root.join(".sa-mod-manager").join("profiles").join("p.json"))
                .fixture("read restored"),
            b"one"
        );
        assert!(!root.join(".sa-mod-manager").join("profiles").join("new.json").exists());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn state_is_not_restored_under_a_run_still_applied()
    {
        // Restoring is refused while the UI's pending run is in the game
        // folder, but not while a run prepared from the command line is. The
        // restore put back an older deploy history without that run's
        // record, so gc stopped protecting its journal and backups, the only
        // way to take its files back out.
        test_backup_root();
        let root = fixture("restore-applied-run");
        let backup = create_state_backup(StateBackupTarget::Game(&root), "test", "manual")
            .fixture("create");
        let journals = root.join(".sa-mod-manager").join("journals");
        fs::create_dir_all(&journals).fixture("create journals");
        let journal = journals.join("run-p-1.journal");
        fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
        crate::planning::record_deploy_event(&root, "prepared", "p", &journal).fixture("record prepare");

        let refused = restore_state_backup(StateBackupTarget::Game(&root), &backup.id);

        assert!(refused.is_err(), "no restore under an applied run");
        assert!(
            crate::workspace::gc::runs_still_applied(&root).contains("run-p-1"),
            "the run keeps its record"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_restore_keeps_the_record_of_a_loader_installed_since()
    {
        // bootstrap-install puts a loader into the game folder and records
        // what it did, the only way bootstrap-uninstall can take it back out.
        // A restore of a snapshot from before the install removed that record
        // with the state it did not hold; the loader stayed in the game with
        // nothing to uninstall it by. The record describes the game folder,
        // like a journal, so a restore leaves it alone.
        test_backup_root();
        let root = fixture("restore-bootstrap-record");
        let backup = create_state_backup(StateBackupTarget::Game(&root), "test", "manual")
            .fixture("create");
        let record = root
            .join(".sa-mod-manager")
            .join("bootstrap-installs")
            .join("asi_loader.json");
        fs::create_dir_all(record.parent().fixture("parent")).fixture("create records");
        fs::write(&record, b"{\"mod_id\":\"asi_loader\"}").fixture("record the install");

        restore_state_backup(StateBackupTarget::Game(&root), &backup.id).fixture("restore");

        assert!(record.is_file(), "the install's record stays");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_snapshot_never_captures_or_restores_a_lock_file()
    {
        // A backup taken while an install held install.lock would, once
        // restored, resurrect the lock and block every later install as an
        // unrecovered transaction.
        test_backup_root();
        let root = fixture("locks");
        let lock = root.join(".sa-mod-manager").join("install.lock");
        fs::write(&lock, b"txid=tx\n").fixture("write lock");
        let backup = create_state_backup(StateBackupTarget::Game(&root), "test", "manual")
            .fixture("create");
        assert!(!fs::read_to_string(
            snapshot_directory(StateBackupTarget::Game(&root), &backup.id).join("manifest.json")
        )
        .fixture("read manifest")
        .contains("install.lock"));

        fs::remove_file(&lock).fixture("the install finishes and releases its lock");
        restore_state_backup(StateBackupTarget::Game(&root), &backup.id).fixture("restore");
        assert!(!lock.exists(), "a restore does not bring a lock back");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn verify_reports_a_corrupt_object()
    {
        test_backup_root();
        let root = fixture("corrupt");
        let backup = create_state_backup(
            StateBackupTarget::Game(&root),
            "test",
            "manual",
        )
        .fixture("create");
        let snapshot_directory_value = snapshot_directory(
            StateBackupTarget::Game(&root),
            &backup.id,
        );
        let manifest = read_manifest(&snapshot_directory_value)
        .fixture("read");
        let object = object_store(StateBackupTarget::Game(&root))
            .object_path(&manifest.files[0].sha256);
        fs::write(&object, b"damaged").fixture("damage object");
        let verify = verify_state_backup(StateBackupTarget::Game(&root), &backup.id)
            .fixture("verify");
        assert!(!verify.ok);
        assert!(!verify.corrupt.is_empty());
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_failed_restore_returns_the_state_to_the_pre_restore_snapshot()
    {
        // A restore that failed part way re-applied the pre-restore snapshot
        // over the files it lists, but files the failed restore had already
        // written and the pre-restore state did not have stayed behind.
        test_backup_root();
        let root = fixture("failed-restore");
        let target = StateBackupTarget::Game(&root);
        let profiles = root.join(".sa-mod-manager").join("profiles");
        fs::write(profiles.join("a_extra.json"), b"extra").fixture("write extra");
        fs::write(profiles.join("z.json"), b"zed").fixture("write z");
        let snapshot = create_state_backup(target, "test", "manual").fixture("snapshot");
        fs::remove_file(profiles.join("a_extra.json")).fixture("delete extra");
        // A folder where the snapshot has a file makes restoring it fail,
        // after `a_extra.json` (earlier in the folder) was restored.
        fs::remove_file(profiles.join("z.json")).fixture("delete z");
        fs::create_dir_all(profiles.join("z.json")).fixture("block z");

        let restore = restore_state_backup(target, &snapshot.id);

        assert!(restore.is_err(), "the restore fails on z.json");
        assert!(
            !profiles.join("a_extra.json").exists(),
            "the state is back to what it was before the restore"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_snapshot_of_unchanged_state_repairs_the_snapshot_it_reuses()
    {
        // With state unchanged, a snapshot reuses the latest one. It returned
        // it without the check-and-repair a new snapshot runs, so a damaged
        // object stayed damaged, even when that snapshot was the one taken
        // before a restore to undo it.
        test_backup_root();
        let root = fixture("reuse-damaged");
        let target = StateBackupTarget::Game(&root);
        let first = create_state_backup(target, "test", "manual").fixture("create");
        let snapshot = snapshot_directory(target, &first.id);
        let manifest = read_manifest(&snapshot).fixture("read");
        let object = object_store(target).object_path(&manifest.files[0].sha256);
        fs::write(&object, b"damaged").fixture("damage object");

        let again = create_state_backup(target, "test", "manual").fixture("snapshot again");

        let verify = verify_state_backup(target, &again.id).fixture("verify");
        assert!(verify.ok, "the snapshot a write relies on verifies: {:?}", verify.corrupt);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_write_is_not_refused_when_old_snapshots_cannot_be_pruned()
    {
        // The snapshot a write needs is taken before old ones are pruned. A
        // prune that failed (an old snapshot's folder held open by Explorer
        // or a scanner) refused the write anyway, so every save failed.
        test_backup_root();
        let root = fixture("prune-blocked");
        let target = StateBackupTarget::Game(&root);
        create_state_backup_inner(target, "test", "manual", Pruning::Keep).fixture("first");
        fs::write(root.join(".sa-mod-manager").join("profiles").join("p.json"), b"two")
            .fixture("change state");
        // Pruning moves old snapshots into a `trash` folder; a file there
        // makes that fail.
        let trash = scope_root(target).join("trash");
        fs::write(&trash, b"not a folder").fixture("block pruning");

        let second = create_state_backup_inner(target, "test", "manual", Pruning::KeepNewest(1));

        fs::remove_file(&trash).fixture("unblock pruning");
        assert!(second.is_ok(), "the write's snapshot was taken: {second:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_test_process_leaves_no_state_backup_root_behind()
    {
        // Every unit-test process writes its state snapshots under one temp
        // folder of its own, and nothing removed it: each `cargo test` left
        // one behind, hundreds a day. The test binary runs the test below in
        // a process of its own and checks that folder after it has exited.
        let program = std::env::current_exe().fixture("the test binary");
        let child = std::process::Command::new(program)
            .args([
                "--exact",
                "workspace::state_backup::tests::a_state_write_in_a_test_process_uses_its_backup_root",
                "--test-threads=1",
            ])
            .env_remove("SA_MOD_MANAGER_STATE_BACKUP_ROOT")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .fixture("start the test process");
        let process = child.id();
        let output = child.wait_with_output().fixture("the test process finishes");
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success() && report.contains("1 passed"), "{report}");

        let backup_root = std::env::temp_dir().join(format!("samm-state-backups-unit-{process}"));
        assert!(
            !backup_root.exists(),
            "the process's backup root is removed when it exits: {}",
            backup_root.display()
        );
    }

    #[test]
    fn a_state_write_in_a_test_process_uses_its_backup_root()
    {
        // Run on its own by the test above; in a full run it is one more write.
        let root = fixture("process-root");
        create_state_backup(StateBackupTarget::Game(&root), "test", "manual").fixture("create");
        assert!(state_backup_base().is_dir(), "the write created the process's backup root");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_state_backup_cannot_restore_a_file_outside_the_game_root()
    {
        // A game snapshot path was refused only when absolute or holding
        // `..`. On Windows a path from the drive root is neither, and joining
        // it onto the game root replaced the root, so a restore wrote the
        // file wherever it named.
        let game_root = env::temp_dir().join("sa-mod-manager-state-escape").join("game");
        let outside = game_root.with_file_name("outside.txt");
        let file = StateBackupFile {
            scope: "game".to_string(),
            path: escaping_name(&outside, "../"),
            sha256: String::new(),
            size: 0,
        };

        let destination = game_snapshot_destination(&game_root, &file);
        assert!(destination.is_err(), "{} is refused: {destination:?}", file.path);
    }

    /// `outside`, named so that joining it onto a folder escapes that folder
    /// past a check for absolute paths and `..`: on Windows, from the drive
    /// root without its drive; elsewhere, where that form does not exist, with
    /// a `..` the old check also refused.
    fn escaping_name(outside: &Path, parent_hops: &str) -> String
    {
        let text = outside.display().to_string();
        return match text.find(':')
        {
            Some(colon) if cfg!(windows) => text[colon + 1..].to_string(),
            _ => format!("{parent_hops}{}", outside.file_name().fixture("file name").to_string_lossy()),
        };
    }

    #[test]
    fn global_snapshots_cover_each_steam_account_record()
    {
        // Steam launch-option records are kept per account beside the shared
        // one; a global snapshot must list and restore them by that name, and
        // nothing else may pass for one.
        assert!(is_steam_account_record_name("steam-launch-options-166881402.json"));
        assert!(!is_steam_account_record_name("steam-launch-options.json"));
        assert!(!is_steam_account_record_name("steam-launch-options-.json"));
        assert!(!is_steam_account_record_name("steam-launch-options-../config.json"));
        assert!(!is_steam_account_record_name("ui-state.json"));
    }

    fn test_backup_root()
    {
        static BASE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        BASE.get_or_init(|| {
            let base = std::env::temp_dir().join(format!(
                "samm-state-backups-{}-{}",
                std::process::id(),
                snapshot_id()
            ));
            // SAFETY: test-only process environment setup; called once before
            // the backup root is read.
            unsafe {
                std::env::set_var("SA_MOD_MANAGER_STATE_BACKUP_ROOT", &base);
            }
            crate::test_support::remove_at_exit(&base);
            return base;
        });
    }

    fn fixture(name: &str) -> PathBuf
    {
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-state-backup-{name}-{}-{}",
            std::process::id(),
            snapshot_id()
        ));
        fs::create_dir_all(root.join(".sa-mod-manager").join("profiles"))
            .fixture("create state");
        fs::write(root.join(".sa-mod-manager").join("profiles").join("p.json"), b"one")
            .fixture("write profile");
        fs::write(root.join(".sa-mod-manager").join("active-profile"), b"p\n")
            .fixture("write active profile");
        fs::create_dir_all(root.join(".sa-mod-manager").join("library").join("huge"))
            .fixture("create library");
        fs::write(
            root.join(".sa-mod-manager").join("library").join("huge").join("blob"),
            vec![SAMPLE_FILLER; SAMPLE_FILE_BYTES],
        )
        .fixture("write library blob");
        return root;
    }
}
