use super::*;
use super::restore::preflight_trash_restore;

/// Fixture values: the trash listing under judgment is what this names.
const SAMPLE_BATCH_COUNT: usize = 2;

#[test]
fn moves_lists_and_restores_paths()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let victim = root.join("victim");
    fs::create_dir_all(&victim).fixture("create fixture");
    fs::write(victim.join("file.bin"), b"data").fixture("write fixture");

    let batch = move_paths_to_trash(&root, "mods", std::slice::from_ref(&victim))
        .fixture("trash move")
        .fixture("a batch exists");
    assert!(!victim.exists());
    let batches = list_trash(&root).fixture("list trash");
    assert_eq!(batches.len(), 1);
    let listed = batches.first().fixture("one trash batch");
    assert_eq!(listed.entries.len(), 1);
    assert!(!listed.in_progress);

    let restored = restore_trash(
        &root,
        batch.file_name().and_then(OsStr::to_str).fixture("batch name"),
        ForceMode::Unforced,
    )
    .fixture("restore");
    assert_eq!(restored, 1);
    assert!(victim.join("file.bin").is_file());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn restore_refuses_to_overwrite_without_force()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-guard-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let victim = root.join("victim.txt");
    fs::write(&victim, b"old").fixture("write fixture");
    let batch = move_paths_to_trash(&root, "file", std::slice::from_ref(&victim))
        .fixture("trash move")
        .fixture("a batch exists");
    fs::write(&victim, b"new").fixture("recreate fixture");
    let name = batch.file_name().and_then(OsStr::to_str).fixture("batch name");
    assert!(restore_trash(&root, name, ForceMode::Unforced).is_err());
    assert_eq!(fs::read(&victim).fixture("read"), b"new");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn restore_refuses_a_damaged_trash_copy()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-damaged-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let victim = root.join("victim.txt");
    fs::write(&victim, b"original").fixture("write fixture");
    let batch = move_paths_to_trash(&root, "file", std::slice::from_ref(&victim))
        .fixture("trash move")
        .fixture("a batch exists");
    let manifest: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(batch.join("manifest.json")).fixture("read manifest"),
    )
    .fixture("parse manifest");
    let trashed = manifest
        .pointer("/entries/0/trashed")
        .and_then(serde_json::Value::as_str)
        .fixture("trashed path");
    fs::write(batch.join(trashed), b"damaged").fixture("damage copy");
    let name = batch.file_name().and_then(OsStr::to_str).fixture("batch name");
    let error = restore_trash(&root, name, ForceMode::Unforced).expect_err("damaged");
    assert!(format!("{error}").contains("damaged"), "{error}");
    assert!(!victim.exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn restore_recreates_a_folder_that_is_gone_since()
{
    // gc trashes a mod's leftover `.replaced-source-*`; removing the mod
    // later takes its whole library folder. Restoring the gc batch then
    // found neither the entry nor its folder, compared the raw path with
    // the resolved game root (`\\?\` on Windows), and refused the
    // restore as escaping the game root.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-gone-parent-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let library = root.join(".sa-mod-manager").join("library").join("foo");
    let leftover = library.join(".replaced-source-foo-1");
    fs::create_dir_all(&leftover).fixture("create fixture");
    fs::write(leftover.join("file.bin"), b"data").fixture("write fixture");
    let batch = move_paths_to_trash(&root, "gc", std::slice::from_ref(&leftover))
        .fixture("trash move")
        .fixture("a batch exists");
    fs::remove_dir_all(&library).fixture("the mod's library folder goes");

    let restored = restore_trash(
        &root,
        batch.file_name().and_then(OsStr::to_str).fixture("batch name"),
        ForceMode::Unforced,
    )
    .fixture("restore into a folder that is gone");

    assert_eq!(restored, 1);
    assert!(leftover.join("file.bin").is_file());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn restore_refuses_a_path_that_escapes_the_batch_or_root()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-escape-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let batch = trash_root(&root).join("escape-batch");
    fs::create_dir_all(&batch).fixture("create batch");
    fs::write(batch.join("payload"), b"x").fixture("write payload");
    let manifest = serde_json::json!({
        "version": 1,
        "created_unix": unix_now(),
        "in_progress": false,
        "entries": [{
            "original": root.join("safe.txt").display().to_string(),
            "trashed": "../payload",
            "kind": "file"
        }]
    });
    fs::write(
        batch.join("manifest.json"),
        serde_json::to_string(&manifest).fixture("serialize"),
    )
    .fixture("write manifest");
    let error = restore_trash(&root, "escape-batch", ForceMode::Unforced).expect_err("escape");
    assert!(format!("{error}").contains("escapes"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn an_interrupted_move_is_listed_restorable_and_never_emptied()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-interrupted-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let moved = root.join("moved.txt");
    let kept = root.join("kept.txt");
    fs::write(&kept, b"keep").fixture("write fixture");
    let batch = trash_root(&root).join("interrupted-batch");
    fs::create_dir_all(batch.join("file")).fixture("create fixture");
    fs::write(batch.join("file/0-moved.txt"), b"moved").fixture("write fixture");
    let manifest = serde_json::json!({
        "version": 1,
        "created_unix": unix_now(),
        "in_progress": true,
        "entries": [
            {
                "original": moved.display().to_string(),
                "trashed": "file/0-moved.txt",
                "kind": "file"
            },
            {
                "original": kept.display().to_string(),
                "trashed": "file/1-kept.txt",
                "kind": "file"
            }
        ]
    });
    fs::write(
        batch.join("manifest.json"),
        serde_json::to_string_pretty(&manifest).fixture("serialize"),
    )
    .fixture("write manifest");

    let batches = list_trash(&root).fixture("list trash");
    assert_eq!(batches.len(), 1);
    assert!(batches.first().is_some_and(|listed| listed.in_progress));
    let (emptied, _) = empty_trash(&root, None).fixture("empty trash");
    assert_eq!(emptied, 0, "an interrupted batch is never emptied");
    assert!(batch.exists());

    let restored = restore_trash(&root, "interrupted-batch", ForceMode::Unforced).fixture("restore");
    assert_eq!(restored, 1, "only the moved path comes back");
    assert_eq!(fs::read(&moved).fixture("read moved"), b"moved");
    assert_eq!(fs::read(&kept).fixture("read kept"), b"keep");
    assert!(!batch.exists());
    fs::remove_dir_all(&root).fixture("remove fixture");
}

/// The two environment folders the fixture moves to the trash.
const SAMPLE_ENVIRONMENT_BODIES: [(&str, &[u8]); 2] =
    [("first", b"first"), ("second", b"second")];

#[test]
fn pruning_a_kind_keeps_only_the_newest_batches()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-kind-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    for (name, body) in SAMPLE_ENVIRONMENT_BODIES
    {
        let path = root.join(name);
        fs::create_dir_all(&path).fixture("create environment");
        fs::write(path.join("payload.bin"), body).fixture("write environment");
        move_paths_to_trash(&root, "cow", &[path]).fixture("move environment");
    }
    let before = list_trash(&root).fixture("list trash");
    assert_eq!(before.len(), SAMPLE_BATCH_COUNT);
    let (removed, bytes) = prune_trash_kind(&root, "cow", 1).fixture("prune");
    assert_eq!(removed, 1);
    assert!(bytes > 0);
    let after = list_trash(&root).fixture("list trash");
    assert_eq!(after.len(), 1);
    assert!(after.first().is_some_and(|listed| !listed.in_progress));
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_trash_manifest_cannot_restore_a_file_from_outside_its_batch()
{
    // A trashed path was refused only when absolute or holding `..`, and
    // restore moves that file into place. On Windows a path from the
    // drive root is neither, so a damaged or edited manifest moved a file
    // from anywhere on the drive into the game folder.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-outside-batch-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game_root = root.join("game");
    let batch = root.join("batch");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::create_dir_all(&batch).fixture("create fixture");
    let outside = root.join("outside.txt");
    fs::write(&outside, b"not trash").fixture("write fixture");
    let manifest = TrashManifest {
        version: 1,
        created_unix: 0,
        in_progress: false,
        entries: vec![TrashEntry {
            original: game_root.join("restored.txt").display().to_string(),
            trashed: escaping_name(&outside, "../"),
            kind: "file".to_string(),
            sha256: None,
            size: None,
        }],
    };

    let trashed = &manifest.entries.first().fixture("one manifest entry").trashed;
    let preflight = preflight_trash_restore(&game_root, &batch, &manifest, ForceMode::Unforced);
    assert!(preflight.is_err(), "{trashed} is refused");
    fs::remove_dir_all(&root).fixture("remove fixture");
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
        Some((_, after_colon)) if cfg!(windows) => after_colon.to_string(),
        _ => format!("{parent_hops}{}", outside.file_name().fixture("file name").to_string_lossy()),
    };
}

#[test]
fn emptying_the_trash_waits_for_a_live_run()
{
    // The command line held the run lock to empty the trash, the UI did
    // not. Each operation now takes it itself, so neither can run under a
    // live run while gc, which already holds it, still prunes.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-locked-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let victim = root.join("victim.txt");
    fs::write(&victim, b"data").fixture("write fixture");
    move_paths_to_trash(&root, "mods", std::slice::from_ref(&victim)).fixture("trash");

    let live_run = crate::planning::acquire_run_lock(&root).fixture("a run is live");
    assert!(empty_trash(&root, None).is_err(), "emptying waits for the run");
    assert_eq!(list_trash(&root).fixture("list").len(), 1, "the batch is kept");
    drop(live_run);
    assert_eq!(empty_trash(&root, None).fixture("empty").0, 1);
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn a_move_that_fails_before_anything_moved_leaves_no_batch()
{
    // A move refused outright (the game holds the environment's files
    // open) left an interrupted batch recording a path that never moved,
    // which doctor then reported as half-trashed data to restore.
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-unmoved-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let state = state_directory(&root);
    fs::create_dir_all(&state).fixture("create fixture");
    // The trash lives in the state folder, and no folder moves into itself.
    let moved = move_paths_to_trash(&root, "cow", std::slice::from_ref(&state));
    assert!(moved.is_err(), "the move is refused");
    assert!(state.is_dir(), "the folder stays where it was");
    assert!(
        list_trash(&root).fixture("list trash").is_empty(),
        "no batch records a path that never moved"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn one_batch_can_be_deleted_without_emptying_the_rest()
{
    // An environment a rebuild replaced (many gigabytes) could only be freed
    // by emptying the whole trash, small run records and kept files included.
    let root = env::temp_dir().join(format!("sa-mod-manager-trash-delete-{}-{}", std::process::id(), unix_now()));
    fs::create_dir_all(&root).fixture("create fixture");
    let old_environment = root.join("old-environment");
    let record = root.join("record");
    for (folder, bytes) in [(&old_environment, b"big".as_slice()), (&record, b"small".as_slice())]
    {
        fs::create_dir_all(folder).fixture("create folder");
        fs::write(folder.join("file.bin"), bytes).fixture("write file");
    }
    let environment_batch = move_paths_to_trash(&root, "cow", std::slice::from_ref(&old_environment))
        .fixture("trash the environment")
        .fixture("a batch");
    move_paths_to_trash(&root, "runs", std::slice::from_ref(&record)).fixture("trash the record");
    let name = environment_batch.file_name().fixture("batch name").to_string_lossy().to_string();

    let freed = delete_trash_batch(&root, &name).fixture("delete one batch");

    assert_eq!(freed, 3);
    let left: Vec<String> = list_trash(&root).fixture("list").into_iter().map(|batch| batch.name).collect();
    assert_eq!(left.len(), 1, "the other batch stays: {left:?}");
    assert!(!left.contains(&name));
    assert!(delete_trash_batch(&root, &name).is_err(), "it is gone");
    assert!(delete_trash_batch(&root, "../record").is_err(), "only a listed batch name is accepted");
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn trash_restore_plugin_fixture(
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile trash restore plugin"))
        .fixture("write trash restore plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.trash-restore").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_trash_restore".to_string()],
        module_path,
    };
}

#[test]
fn a_trash_restore_plugin_can_accept_or_reject_a_restore()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-restore-plugin-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let entries = vec!["C:/game/data/file.dat".to_string()];
    let accept = trash_restore_plugin_fixture(&root, "accept", r#"{"accepted":true}"#);
    super::restore::validate_trash_restore_with_plugins(
        &[accept],
        &root,
        "batch-1",
        ForceMode::Unforced,
        &entries,
    )
    .fixture("accept restore");
    let reject = trash_restore_plugin_fixture(
        &root,
        "reject",
        r#"{"accepted":false,"reason":"restore policy violation"}"#,
    );
    let error = super::restore::validate_trash_restore_with_plugins(
        &[reject],
        &root,
        "batch-1",
        ForceMode::Forced,
        &entries,
    )
    .expect_err("a rejecting plugin refuses the restore");
    let message = error.to_string();
    assert!(
        message.contains("seventh.trash-restore") && message.contains("restore policy violation"),
        "{message}"
    );
    let invalid = trash_restore_plugin_fixture(&root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::restore::validate_trash_restore_with_plugins(
        &[invalid],
        &root,
        "batch-1",
        ForceMode::Unforced,
        &entries,
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.trash-restore")
            && message.contains("invalid trash restore verdict"),
        "{message}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

fn trash_delete_plugin_fixture(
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
    fs::write(&module_path, wat::parse_str(&wat).expect("compile trash delete plugin"))
        .fixture("write trash delete plugin");
    return crate::capabilities::package_store::ExternalPluginSpec {
        id: crate::prelude::CodecId::parse("seventh.trash-delete").expect("valid plugin id"),
        module: format!("{name}.wasm"),
        contract: crate::capabilities::package_store::EXTERNAL_PLUGIN_CONTRACT.to_string(),
        operations: vec!["validate_trash_delete".to_string()],
        module_path,
    };
}

#[test]
fn a_trash_delete_plugin_can_accept_or_reject_a_delete()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-delete-plugin-{}-{}",
        std::process::id(),
        unix_now()
    ));
    fs::create_dir_all(&root).fixture("create fixture");
    let batches = vec!["batch-1".to_string()];
    let accept = trash_delete_plugin_fixture(&root, "accept", r#"{"accepted":true}"#);
    super::retention::validate_trash_delete_with_plugins(
        &[accept],
        &root,
        &batches,
        Some(7),
    )
    .fixture("accept delete");
    let reject = trash_delete_plugin_fixture(
        &root,
        "reject",
        r#"{"accepted":false,"reason":"delete policy violation"}"#,
    );
    let error = super::retention::validate_trash_delete_with_plugins(
        &[reject],
        &root,
        &batches,
        None,
    )
    .expect_err("a rejecting plugin refuses the delete");
    let message = error.to_string();
    assert!(
        message.contains("seventh.trash-delete") && message.contains("delete policy violation"),
        "{message}"
    );
    let invalid = trash_delete_plugin_fixture(&root, "invalid", r#"{"accepted":"yes"}"#);
    let error = super::retention::validate_trash_delete_with_plugins(
        &[invalid],
        &root,
        &batches,
        None,
    )
    .expect_err("a malformed verdict is refused");
    let message = error.to_string();
    assert!(
        message.contains("seventh.trash-delete")
            && message.contains("invalid trash delete verdict"),
        "{message}"
    );
    fs::remove_dir_all(&root).fixture("remove fixture");
}

#[test]
fn trash_manifest_refuses_duplicate_entries()
{
    let root = env::temp_dir().join(format!(
        "sa-mod-manager-trash-duplicate-entry-{}-{}",
        std::process::id(),
        unix_now()
    ));
    let game_root = root.join("game");
    let batch = root.join("batch");
    fs::create_dir_all(&game_root).fixture("create fixture");
    fs::create_dir_all(&batch).fixture("create fixture");
    let original = game_root.join("same.txt").display().to_string();
    let entry = TrashEntry {
        original,
        trashed: "same.txt".to_string(),
        kind: "file".to_string(),
        sha256: None,
        size: None,
    };
    let manifest = TrashManifest {
        version: 1,
        created_unix: 0,
        in_progress: false,
        entries: vec![entry.clone(), entry],
    };
    let error = preflight_trash_restore(&game_root, &batch, &manifest, ForceMode::Unforced)
        .expect_err("duplicate manifest entries are refused");
    assert!(error.to_string().contains("more than once"), "{error}");
    assert!(error.to_string().contains("same.txt"), "{error}");
    fs::remove_dir_all(&root).fixture("remove fixture");
}
