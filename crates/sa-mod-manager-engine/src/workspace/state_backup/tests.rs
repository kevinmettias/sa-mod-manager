use super::*;
use super::capture::snapshot_id;
use super::restore::game_snapshot_destination;

/// Fixture values: the state backup under judgment is what these name.
const SAMPLE_FILE_BYTES: usize = 1024;
const SAMPLE_FILLER: u8 = 9;
const SAMPLE_MIN_FILES: usize = 2;

#[test]
fn snapshot_excludes_large_content_and_restores_control_files()
{
    test_backup_root();
    let root = test_fixture("restore");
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
    let root = test_fixture("restore-applied-run");
    let backup = create_state_backup(StateBackupTarget::Game(&root), "test", "manual")
        .fixture("create");
    let journals = root.join(".sa-mod-manager").join("journals");
    fs::create_dir_all(&journals).fixture("create journals");
    let journal = journals.join("run-p-1.journal");
    fs::write(&journal, "version=1\nmode=ephemeral-run\n").fixture("write journal");
    crate::planning::record_deploy_event(&root, crate::model::DeployEventKind::Prepared, "p", &journal).fixture("record prepare");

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
    let root = test_fixture("restore-bootstrap-record");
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
    let root = test_fixture("locks");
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
    let root = test_fixture("corrupt");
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
        .object_path(&manifest.files.first().expect("a backed-up file").sha256);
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
    let root = test_fixture("failed-restore");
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
    let root = test_fixture("reuse-damaged");
    let target = StateBackupTarget::Game(&root);
    let first = create_state_backup(target, "test", "manual").fixture("create");
    let snapshot = snapshot_directory(target, &first.id);
    let manifest = read_manifest(&snapshot).fixture("read");
    let object = object_store(target)
        .object_path(&manifest.files.first().expect("a backed-up file").sha256);
    fs::write(&object, b"damaged").fixture("damage object");

    let again = create_state_backup(target, "test", "manual").fixture("snapshot again");

    let verify = verify_state_backup(target, &again.id).fixture("verify");
    assert!(verify.ok, "the snapshot a write relies on verifies: {:?}", verify.corrupt);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_file_rewritten_or_removed_during_a_snapshot_is_recorded_as_copied()
{
    // Another copy of the manager rewrote the game's version record between
    // the walk and the copy, and the snapshot refused the write it guarded:
    // "content hash mismatch for ...\game\version.json".
    test_backup_root();
    let root = test_fixture("rewritten");
    let target = StateBackupTarget::Game(&root);
    let state = root.join(".sa-mod-manager");
    let plan = plan_files(target).fixture("plan");
    fs::write(state.join("profiles").join("p.json"), b"two").fixture("rewrite profile");
    fs::remove_file(state.join("active-profile")).fixture("remove active profile");
    let store = object_store(target);

    let captured = super::capture::capture_files(&store, &plan).fixture("capture");

    let profile = captured
        .iter()
        .find(|file| return file.path.ends_with("profiles/p.json"))
        .expect("the rewritten profile is in the snapshot");
    assert_eq!(profile.sha256, sha256_file(&state.join("profiles").join("p.json")).fixture("hash"));
    assert_eq!(profile.size, 3);
    assert!(store.holds_intact(&profile.sha256));
    assert!(
        !captured.iter().any(|file| return file.path.ends_with("active-profile")),
        "a file gone before its copy is not in the snapshot"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn what_the_store_holds_already_is_copied_again_only_after_a_write()
{
    test_backup_root();
    let root = test_fixture("held");
    let target = StateBackupTarget::Game(&root);
    let profile = root.join(".sa-mod-manager").join("profiles").join("p.json");
    create_state_backup(target, "test", "manual").fixture("the first snapshot");
    let store = object_store(target);
    let held = sha256_file(&profile).fixture("hash");
    let hash_of_the_profile = |plan: &[super::file_plan::PlannedFile]| {
        let captured = super::capture::capture_files(&store, plan).fixture("capture");
        let profile = captured.into_iter().find(|file| return file.path.ends_with("profiles/p.json"));
        return profile.expect("the profile is in the snapshot").sha256;
    };

    // Other bytes under the time and the size of the plan are not looked at: the file
    // is not read a second time.
    let mut plan = plan_files(target).fixture("plan");
    fs::write(&profile, b"two").fixture("rewrite the profile");
    let written = fs::metadata(&profile).and_then(|metadata| return metadata.modified()).ok();
    for file in plan.iter_mut().filter(|file| return file.source == profile)
    {
        file.modified = written;
    }
    assert_eq!(hash_of_the_profile(&plan), held);

    let before = written.and_then(|time| return time.checked_sub(std::time::Duration::from_secs(1)));
    for file in plan.iter_mut().filter(|file| return file.source == profile)
    {
        file.modified = before;
    }
    let rewritten = sha256_file(&profile).fixture("hash");
    assert_eq!(hash_of_the_profile(&plan), rewritten);
    assert!(store.holds_intact(&rewritten));

    // A damaged object is mended from the file, however old that is.
    let plan = plan_files(target).fixture("plan");
    fs::write(store.object_path(&rewritten), b"damaged").fixture("damage the object");
    assert_eq!(hash_of_the_profile(&plan), rewritten);
    assert!(store.holds_intact(&rewritten));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_write_is_not_refused_when_old_snapshots_cannot_be_pruned()
{
    // The snapshot a write needs is taken before old ones are pruned. A
    // prune that failed (an old snapshot's folder held open by Explorer
    // or a scanner) refused the write anyway, so every save failed.
    test_backup_root();
    let root = test_fixture("prune-blocked");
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
fn a_snapshot_that_was_cut_off_goes_with_the_whole_ones_of_its_age()
{
    let root = test_fixture("cut-off");
    let target = StateBackupTarget::Game(&root);
    let cut_off = create_state_backup(target, "test", "manual").fixture("create");
    let directory = snapshot_directory(target, &cut_off.id);
    let mut manifest = read_manifest(&directory).fixture("read manifest");
    manifest.in_progress = true;
    write_manifest(&directory, &manifest).fixture("write manifest");

    let profile = root.join(".sa-mod-manager").join("profiles").join("p.json");
    fs::write(&profile, b"two").fixture("change the state");
    let whole = create_state_backup(target, "test", "manual").fixture("create the next");

    assert_eq!(prune_state_backups(target, 1).fixture("prune"), 1);
    let left = list_state_backups(target).fixture("list");
    let ids: Vec<&str> = left.iter().map(|entry| return entry.id.as_str()).collect();
    assert_eq!(ids, [whole.id.as_str()]);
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
    let root = test_fixture("process-root");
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
    return match text.split_once(':')
    {
        Some((_, after_drive)) if cfg!(windows) => after_drive.to_string(),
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
    // scope: allow: the test backup root is created once per test process and reused by every case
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

fn test_fixture(name: &str) -> PathBuf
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

fn state_restore_plugin_fixture(
    game_root: &Path,
    name: &str,
    response: &str,
) -> crate::capabilities::package_store::ExternalPluginSpec
{
    let plugins = game_root.join("plugins");
    fs::create_dir_all(&plugins).fixture("create plugin fixture folder");
    let module_path = plugins.join(format!("{name}.wasm"));
    let escaped = response
        .replace('\\', "\\\\")
        .replace('"', "\\\"");
    let wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (global $next (mut i32) (i32.const 4096))
            (func (export "alloc") (param $len i32) (result i32)
                (local $ptr i32)
                (local.set $ptr (global.get $next))
                (global.set $next (i32.add (local.get $ptr) (local.get $len)))
                (local.get $ptr))
            (data (i32.const 0) "{escaped}")
            (func (export "run") (param i32 i32) (result i64)
                (i64.const {})))"#,
        response.len()
    );
    fs::write(&module_path, wat::parse_str(&wat).expect("compile state restore plugin"))
        .fixture("write state restore plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.state-restore").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::MODULE_CONTRACT.to_string(),
        operations: vec!["validate_state_restore".to_string()],
        module_path,
    };
}

#[test]
fn a_state_restore_plugin_can_accept_or_reject_a_restore()
{
    let root = test_fixture("state_restore_plugin");
    let accept = state_restore_plugin_fixture(&root, "accept", r#"{"accepted":true}"#);
    super::restore::validate_state_restore_with_plugins(&[accept], &root, "backup-1", 2)
        .fixture("accept restore");
    let reject = state_restore_plugin_fixture(
        &root,
        "reject",
        r#"{"accepted":false,"reason":"state restore policy violation"}"#,
    );
    let error = super::restore::validate_state_restore_with_plugins(
        &[reject],
        &root,
        "backup-1",
        2,
    )
    .expect_err("a rejecting plugin refuses the restore");
    let message = error.to_string();
    assert!(
        message.contains("seventh.state-restore")
            && message.contains("state restore policy violation"),
        "{message}"
    );
    let invalid = state_restore_plugin_fixture(&root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::restore::validate_state_restore_with_plugins(
        &[invalid],
        &root,
        "backup-1",
        2,
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.state-restore")
            && message.contains("invalid state restore verdict"),
        "{message}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn state_backup_manifest_refuses_duplicate_entries()
{
    let directory = test_fixture("duplicate-manifest-entry");
    let file = StateBackupFile {
        scope: "game".to_string(),
        path: "data/same.bin".to_string(),
        sha256: "abc".to_string(),
        size: 1,
    };
    let manifest = StateBackupManifest {
        version: MANIFEST_VERSION,
        id: "backup".to_string(),
        scope: "game".to_string(),
        game_root: None,
        reason: "test".to_string(),
        created_unix: 1,
        trigger: "manual".to_string(),
        in_progress: false,
        files: vec![file.clone(), file],
        digest: String::new(),
    };
    write_manifest(&directory, &manifest).expect("write duplicate manifest");
    let error = read_manifest(&directory).expect_err("duplicate entries are refused");
    assert!(error.to_string().contains("same.bin"), "{error}");
    assert!(error.to_string().contains("more than once"), "{error}");
    fs::remove_dir_all(&directory).fixture("remove fixture");
}
