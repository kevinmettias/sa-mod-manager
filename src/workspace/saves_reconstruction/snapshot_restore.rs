//! Restoring a verified save snapshot into the save root behind a pre-restore safety snapshot.

use crate::workspace::save_sets::{SaveFileManifest, SaveRecency, effective_mtimes, set_file_mtime_nanos};
use crate::workspace::saves::{SaveSnapshot, SnapshotRequest, snapshot_saves_keeping};
use crate::prelude::{
    AppError, ErrorContext, MAX_CONTROL_FILE_BYTES, ForceMode, Path,
    ResolvedSavePolicy, SaveBackupMode, Serialize, copy_file_atomic, fs, read_capped,
    sha256_file, unix_now,
};
use super::{SnapshotOrigin, provenance_path, append_jsonl};
use super::restore_request::{RestoredRoot, RestoredSave, SaveRestoreRequest};
use super::snapshot_into_set::{restore_into_set, set_away_from_folder};

const NANOS_PER_SECOND: u64 = 1_000_000_000;

/// Let package-declared executable plugins validate a snapshot restore before
/// the safety snapshot or any live save is touched.
fn validate_save_restore(
    game_root: &Path,
    snapshot: &SaveSnapshot,
    save_root: &Path,
    force: bool,
) -> Result<(), AppError>
{
    let context = crate::game::GameContext::resolve(game_root);
    let Some(spec) = context.plugins_spec() else
    {
        return Ok(());
    };
    return validate_save_restore_with_plugins(
        &spec.plugins,
        game_root,
        snapshot,
        save_root,
        force,
    );
}

fn snapshot_request<'a>(
    snapshot: &'a SaveSnapshot,
    save_root: &Path,
    force: bool,
) -> SaveRestoreRequest<'a>
{
    return SaveRestoreRequest {
        snapshot: &snapshot.id,
        profile: Some(&snapshot.profile),
        set: None,
        reason: &snapshot.reason,
        force,
        roots: vec![RestoredRoot { path: save_root.display().to_string(), label: "" }],
        files: snapshot
            .files
            .iter()
            .map(|file| {
                return RestoredSave { name: &file.name, bytes: file.bytes, sha256: &file.sha256 };
            })
            .collect(),
    };
}

fn validate_save_restore_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    snapshot: &SaveSnapshot,
    save_root: &Path,
    force: bool,
) -> Result<(), AppError>
{
    let payload = snapshot_request(snapshot, save_root, force).payload()?;
    return validate_save_write_with_plugins(plugins, game_root, "save restore", &payload);
}

/// Run package-declared `validate_save_restore` plugins over one save-write
/// payload before live save files are touched.
pub(crate) fn validate_save_write_with_plugins(
    plugins: &[crate::capabilities::package_store::ExternalPluginSpec],
    game_root: &Path,
    action: &str,
    payload: &serde_json::Value,
) -> Result<(), AppError>
{
    for plugin in plugins
    {
        if !plugin.declares_operation(crate::capabilities::PluginOperation::ValidateSaveRestore)
        {
            continue;
        }
        let response = crate::adapter_codecs::CodecSet::invoke_plugin(
            plugin,
            game_root,
            crate::capabilities::PluginOperation::ValidateSaveRestore.id(),
            payload,
        )?;
        let verdict_action = if action == "save restore"
        {
            "restore"
        }
        else
        {
            action
        };
        let accepted = response
            .get("accepted")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(|| {
                AppError::Usage(format!(
                    "plugin `{}` returned an invalid {verdict_action} verdict",
                    plugin.id
                ))
            })?;
        if !accepted
        {
            let reason = response
                .get("reason")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("no reason given");
            return Err(AppError::Usage(format!(
                "plugin `{}` rejected the {action}: {reason}",
                plugin.id
            )));
        }
    }
    return Ok(());
}

/// Result of restoring one snapshot.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveRestoreResult
{
    pub(crate) snapshot: String,
    pub(crate) restored: usize,
    pub(crate) safety_snapshot: Option<String>,
    /// The save set that has the saves as its newest revision, when the save
    /// folder holds another set's and was left as it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) save_set: Option<String>,
}

/// Restore a named snapshot (directory name or full path) into the save root.
/// Refuses when a live save is newer than the snapshot unless `force`, and
/// when the snapshot is of another save folder unless `origin` accepts any.
pub(crate) fn restore_save_snapshot(
    game_root: &Path,
    policy: &ResolvedSavePolicy,
    selector: &str,
    force: ForceMode,
    origin: SnapshotOrigin,
) -> Result<SaveRestoreResult, AppError>
{
    let force = force.is_forced();
    let save_root = policy.required_save_root()?;
    let path = Path::new(selector);
    let directory = if path.is_dir() {
        path.to_path_buf()
    } else {
        policy.backup_dir.join(selector)
    };
    let manifest_path = directory.join("snapshot.json");
    let text = read_capped(&manifest_path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read snapshot {}", manifest_path.display()))?;
    let snapshot: SaveSnapshot = serde_json::from_str(&text)
        .map_err(|err| AppError::Usage(format!("invalid snapshot manifest: {err}")))?;
    origin.ensure_accepts(&policy.backup_dir, save_root, &snapshot)?;

    // Verify every snapshot file before changing anything: a corrupt or missing
    // snapshot must never partially overwrite the live saves.
    let mut damaged = Vec::new();
    for file in &snapshot.files
    {
        // The manifest names each file relative to the save folder; one that
        // leaves it (`..`, an absolute path, a drive) is not a save slot.
        if !crate::reporting::is_contained_relative_path(&file.name)
        {
            return Err(AppError::Usage(format!(
                "snapshot {} names a file outside the save folder: {}; refusing to restore",
                snapshot.id, file.name
            )));
        }
        let source = directory.join(&file.name);
        if !source.is_file()
        {
            damaged.push(format!("{} (missing)", file.name));
            continue;
        }
        let actual = sha256_file(&source)?;
        if !actual.eq_ignore_ascii_case(&file.sha256)
        {
            damaged.push(format!("{} (hash mismatch)", file.name));
        }
    }
    if !damaged.is_empty()
    {
        return Err(AppError::Tool(format!(
            "snapshot {} is damaged; refusing to restore: {}",
            snapshot.id,
            damaged.join(", ")
        )));
    }

    if let Some(set) = set_away_from_folder(game_root, &snapshot, save_root)?
    {
        validate_save_restore(game_root, &snapshot, save_root, force)?;
        return restore_into_set(game_root, &snapshot, &directory, &set);
    }

    if !force
    {
        for file in &snapshot.files
        {
            let live = save_root.join(&file.name);
            let Ok(metadata) = fs::metadata(&live) else {
                continue;
            };
            let live_mtime = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            if live_mtime > snapshot.created_unix
            {
                return Err(AppError::Usage(format!(
                    "save `{}` is newer than snapshot {}; stop the game and pass --force to overwrite it",
                    file.name, snapshot.id
                )));
            }
        }
    }

    validate_save_restore(game_root, &snapshot, save_root, force)?;

    let safety = copy_live_saves_first(game_root, policy, &snapshot, &directory)?;
    // Record the intent before the first byte is copied: if the restore is
    // interrupted, the history still names the safety snapshot that holds the
    // pre-restore saves.
    let history = provenance_path(game_root, "restores.jsonl");
    append_jsonl(
        &history,
        &serde_json::json!({
            "version": 1,
            "kind": "restore-started",
            "snapshot": snapshot.id,
            "profile": snapshot.profile,
            "files": snapshot.files.len(),
            "safety_snapshot": safety.clone(),
            "started_unix": unix_now(),
        }),
    )?;
    let restored = copy_snapshot_files(game_root, &snapshot, &directory, save_root).map_err(|err| {
        let way_back = match &safety
        {
            Some(safety) => format!(
                "the saves from before it are in snapshot {safety}, and `saves restore {safety} --yes --force` puts them back"
            ),
            None => "there were no saves to copy before it".to_string(),
        };
        return err.context(format!("the restore of snapshot {} stopped part way; {way_back}", snapshot.id));
    })?;
    append_jsonl(
        &history,
        &serde_json::json!({
            "version": 1,
            "kind": "restored",
            "snapshot": snapshot.id,
            "profile": snapshot.profile,
            "restored": restored,
            "safety_snapshot": safety,
            "restored_unix": unix_now(),
        }),
    )?;
    return Ok(SaveRestoreResult {
        snapshot: snapshot.id,
        restored,
        safety_snapshot: safety,
        save_set: None,
    });
}

/// Snapshot whatever is live right now before a restore overwrites it, and
/// name that snapshot. The save backup mode says whether a launch takes a
/// snapshot; a restore replaces saves, so it takes one in every mode. `None`
/// when the save folder holds no saves.
fn copy_live_saves_first(
    game_root: &Path,
    policy: &ResolvedSavePolicy,
    snapshot: &SaveSnapshot,
    directory: &Path,
) -> Result<Option<String>, AppError>
{
    let save_root = policy.required_save_root()?;
    if !save_root.try_exists().with_context(|| format!("look for {}", save_root.display()))?
    {
        return Ok(None);
    }
    let policy = ResolvedSavePolicy { mode: SaveBackupMode::Snapshot, ..policy.clone() };
    // Its retention prune must not remove the snapshot being restored.
    let safety = snapshot_saves_keeping(SnapshotRequest {
        game_root,
        profile_name: &snapshot.profile,
        policy: &policy,
        reason: "pre-restore",
        keep: Some(directory),
    })
    .map_err(|err| err.context("create the pre-restore safety snapshot"))?;
    return Ok(safety.map(|safety| safety.id));
}

/// Copy every file of a verified snapshot into the save folder and give each
/// the modification time it had there. Returns how many were copied.
pub(super) fn copy_snapshot_files(
    game_root: &Path,
    snapshot: &SaveSnapshot,
    directory: &Path,
    save_root: &Path,
) -> Result<usize, AppError>
{
    let mut restored = 0usize;
    for file in &snapshot.files
    {
        let source = directory.join(&file.name);
        // Every file was verified present before; one missing now was removed
        // underneath the restore. Reporting success with fewer files would
        // hide that the live saves are only partly restored.
        if !source.is_file()
        {
            return Err(AppError::Tool(format!(
                "snapshot file {} disappeared during the restore after {restored} file(s)",
                source.display()
            )));
        }
        let destination = save_root.join(&file.name);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
        }
        // Players mark saves read-only to keep them; Windows refuses to
        // replace such a file, and the restore would stop half way.
        sa_mod_manager_file_system::clear_read_only(&destination)
            .with_context(|| format!("make {} writable", destination.display()))?;
        copy_file_atomic(&source, &destination).with_context(|| {
            format!(
                "restore {} to {}",
                source.display(),
                destination.display()
            )
        })?;
        restored = restored.saturating_add(1);
    }
    date_restored_files(game_root, snapshot, directory, save_root)?;
    return Ok(restored);
}

/// Put each restored file's modification time back where the snapshot
/// recorded it: GTA IV loads the newest file it finds. The snapshot records
/// whole seconds, so saves that share the newest second are ordered by what
/// was played, as a save set orders them.
fn date_restored_files(
    game_root: &Path,
    snapshot: &SaveSnapshot,
    directory: &Path,
    save_root: &Path,
) -> Result<(), AppError>
{
    let files: Vec<SaveFileManifest> = snapshot
        .files
        .iter()
        .map(|file| {
            return SaveFileManifest {
                path: file.name.clone(),
                sha256: file.sha256.clone(),
                bytes: file.bytes,
                // Zero is what a snapshot records when the time could not be read.
                mtime_unix_nanos: (file.mtime_unix > 0)
                    .then(|| return file.mtime_unix.saturating_mul(NANOS_PER_SECOND)),
            };
        })
        .collect();
    let listed: Vec<&SaveFileManifest> = files.iter().collect();
    let times = effective_mtimes(
        &SaveRecency::for_game(game_root),
        &listed,
        |_| return None,
        |file| return Some(directory.join(&file.path)),
        None,
    );
    for (name, nanos) in times
    {
        set_file_mtime_nanos(&save_root.join(&name), nanos)?;
    }
    return Ok(());
}

#[cfg(test)]
mod plugin_tests
{
    use super::*;
    use crate::workspace::saves::SaveSnapshot;

    fn restore_plugin(name: &str, response: &str) -> (std::path::PathBuf, crate::capabilities::package_store::ExternalPluginSpec)
    {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos());
        let root = std::env::temp_dir().join(format!(
            "sa-mod-manager-restore-plugin-{name}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&root).expect("create fixture root");
        let escaped = response.replace('"', "\\\"");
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
        let module_path = root.join("restore.wasm");
        std::fs::write(&module_path, wat::parse_str(&wat).expect("compile plugin")).expect("write plugin");
        let plugin = crate::capabilities::package_store::ExternalPluginSpec {
            id: crate::prelude::CodecId::parse("seventh.restore").expect("valid plugin id"),
            module: "restore.wasm".to_string(),
            contract: crate::capabilities::package_store::MODULE_CONTRACT.to_string(),
            operations: vec!["validate_save_restore".to_string()],
            module_path,
        };
        return (root, plugin);
    }

    fn sample_snapshot() -> SaveSnapshot
    {
        return SaveSnapshot {
            saves_of: None,
            version: 1,
            id: "snap-1".to_string(),
            created_unix: 1,
            profile: "default".to_string(),
            reason: "test".to_string(),
            directory: "backups/snap-1".to_string(),
            files: Vec::new(),
            total_bytes: 0,
            save_root: None,
        };
    }

    #[test]
    fn a_plugin_reads_the_same_request_for_a_snapshot_as_for_a_save_set()
    {
        let snapshot = sample_snapshot();
        let request = snapshot_request(&snapshot, Path::new("saves"), true)
            .payload()
            .expect("describe the restore");
        assert_eq!(
            request,
            serde_json::json!({
                "snapshot": "snap-1",
                "profile": "default",
                "set": null,
                "reason": "test",
                "force": true,
                "roots": [{ "path": "saves", "label": "" }],
                "files": [],
            })
        );
    }

    #[test]
    fn a_restore_plugin_returning_an_invalid_verdict_is_refused()
    {
        let (root, plugin) = restore_plugin("invalid", r#"{"accepted":"yes"}"#);
        let error = validate_save_restore_with_plugins(
            &[plugin],
            &root,
            &sample_snapshot(),
            &root.join("saves"),
            false,
        )
        .expect_err("a malformed verdict is refused");
        let message = error.to_string();
        assert!(
            message.contains("seventh.restore") && message.contains("invalid restore verdict"),
            "{message}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }

    #[test]
    fn a_restore_plugin_can_reject_a_snapshot_restore()
    {
        let (root, plugin) = restore_plugin("reject", r#"{"accepted":false,"reason":"keep live saves"}"#);
        let error = validate_save_restore_with_plugins(
            &[plugin],
            &root,
            &sample_snapshot(),
            &root.join("saves"),
            false,
        )
        .expect_err("a rejecting plugin refuses the restore");
        let message = error.to_string();
        assert!(
            message.contains("seventh.restore") && message.contains("keep live saves"),
            "{message}"
        );
        std::fs::remove_dir_all(&root).expect("remove fixture root");
    }
}
