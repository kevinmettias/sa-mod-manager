//! Verified snapshots of manager control state.
//!
//! Large content keeps its existing recovery paths (run journals and
//! `backup-store`, trash, environments, update versions and save sessions).
//! This module protects the small authoritative files those paths assume are
//! intact: profiles, mod configs, active-profile, settings, registries and
//! metadata.
use crate::prelude::*;

/// A backup listing names at most this many example files per issue.
const EVIDENCE_SAMPLE_LIMIT: usize = 16;
use super::content_identity::sha256_bytes;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

// scope: allow: the counter only makes generated names unique within this process and carries no other state
static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);
// scope: allow: this value is the process's own registry, written only by its owning module
static RESTORING: AtomicBool = AtomicBool::new(false);

const MANIFEST_VERSION: u32 = 1;
const MANIFEST_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// How a write is classified for the `destructive-only` snapshot setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StateWriteKind
{
    Routine,
    Destructive,
}

#[derive(Clone, Copy)]
pub(crate) enum StateBackupTarget<'a>
{
    Game(&'a Path),
    Global,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateBackupEntry
{
    pub(crate) id: String,
    pub(crate) scope: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_root: Option<String>,
    pub(crate) reason: String,
    pub(crate) created_unix: u64,
    pub(crate) trigger: String,
    pub(crate) in_progress: bool,
    pub(crate) files: usize,
    pub(crate) bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) digest: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateBackupVerifyReport
{
    pub(crate) id: String,
    pub(crate) ok: bool,
    pub(crate) missing: Vec<String>,
    pub(crate) corrupt: Vec<String>,
    pub(crate) in_progress: bool,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct StateBackupRestoreReport
{
    pub(crate) id: String,
    pub(crate) restored: usize,
    pub(crate) removed: usize,
    pub(crate) pre_restore: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StateBackupFile
{
    scope: String,
    path: String,
    sha256: String,
    size: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StateBackupManifest
{
    version: u32,
    id: String,
    scope: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    game_root: Option<String>,
    reason: String,
    created_unix: u64,
    trigger: String,
    in_progress: bool,
    #[serde(default)]
    files: Vec<StateBackupFile>,
    #[serde(default)]
    digest: String,
}

struct PlannedFile
{
    scope: String,
    path: String,
    source: PathBuf,
    sha256: String,
    size: u64,
}

/// Snapshot before a game-state write when the configured mode asks for it.
pub(crate) fn before_game_state_write(
    game_root: &Path,
    reason: &str,
    kind: StateWriteKind,
) -> Result<(), AppError>
{
    if !is_snapshot_due(kind)
    {
        return Ok(());
    }
    let _ = create_state_backup(
        StateBackupTarget::Game(game_root),
        reason,
        "automatic",
    )?;
    return Ok(());
}

/// Snapshot before a global-state write (settings, instance registry, Steam
/// launch-option record).
pub(crate) fn before_global_state_write(
    reason: &str,
    kind: StateWriteKind,
) -> Result<(), AppError>
{
    if !is_snapshot_due(kind)
    {
        return Ok(());
    }
    let _ = create_state_backup(StateBackupTarget::Global, reason, "automatic")?;
    return Ok(());
}

pub(crate) fn create_state_backup(
    target: StateBackupTarget<'_>,
    reason: &str,
    trigger: &str,
) -> Result<StateBackupEntry, AppError>
{
    return create_state_backup_inner(
        target,
        reason,
        trigger,
        Pruning::KeepNewest(crate::settings::state_backup_keep()),
    );
}

pub(crate) fn list_state_backups(
    target: StateBackupTarget<'_>,
) -> Result<Vec<StateBackupEntry>, AppError>
{
    let root = scope_root(target);
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut backups = Vec::new();
    for entry in entries.filter_map(|entry| entry.ok())
    {
        if !entry.path().is_dir()
        {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name == "objects" || name == "trash"
        {
            continue;
        }
        match read_manifest(&entry.path())
        {
            Ok(manifest) => backups.push(entry_from_manifest(&manifest)),
            Err(err) => backups.push(StateBackupEntry {
                id: name,
                scope: scope_key(target).to_string(),
                game_root: game_root_string(target),
                reason: String::new(),
                created_unix: 0,
                trigger: String::new(),
                in_progress: true,
                files: 0,
                bytes: 0,
                digest: None,
                error: Some(err.to_string()),
            }),
        }
    }
    backups.sort_by(|left, right| right.id.cmp(&left.id));
    return Ok(backups);
}

/// Whether a new state backup also prunes older ones, and how many it keeps.
#[derive(Clone, Copy)]
enum Pruning
{
    KeepNewest(usize),
    Keep,
}

impl Pruning
{
    fn keep_newest(self) -> Option<usize>
    {
        return match self
        {
            Pruning::KeepNewest(count) => Some(count),
            Pruning::Keep => None,
        };
    }
}

pub(crate) fn verify_state_backup(
    target: StateBackupTarget<'_>,
    id: &str,
) -> Result<StateBackupVerifyReport, AppError>
{
    let snapshot_directory_value_2 = snapshot_directory(target, id);
    let manifest = read_manifest(&snapshot_directory_value_2)?;
    let mut missing = Vec::new();
    let mut corrupt = Vec::new();
    for file in &manifest.files
    {
        let object = object_store(target).object_path(&file.sha256);
        if !object.is_file()
        {
            missing.push(format!("{}:{}", file.scope, file.path));
            continue;
        }
        match sha256_file(&object)
        {
            Ok(actual) if actual == file.sha256 => {}
            _ => corrupt.push(format!("{}:{}", file.scope, file.path)),
        }
    }
    return Ok(StateBackupVerifyReport {
        id: manifest.id.clone(),
        ok: !manifest.in_progress && missing.is_empty() && corrupt.is_empty(),
        missing,
        corrupt,
        in_progress: manifest.in_progress,
    });
}

pub(crate) fn restore_state_backup(
    target: StateBackupTarget<'_>,
    id: &str,
) -> Result<StateBackupRestoreReport, AppError>
{
    let snapshot_directory_value = snapshot_directory(target, id);
    let manifest = read_manifest(&snapshot_directory_value)?;
    if manifest.in_progress
    {
        return Err(AppError::Usage(format!(
            "state backup {id} was interrupted and cannot be restored"
        )));
    }
    let verify = verify_state_backup(target, id)?;
    if !verify.ok
    {
        return Err(AppError::Usage(format!(
            "state backup {id} is damaged ({} missing, {} corrupt); restore refused",
            verify.missing.len(),
            verify.corrupt.len()
        )));
    }
    let _restore_guard = RestoreGuard::new();
    let _lock = match target
    {
        StateBackupTarget::Game(game_root) =>
        {
            ensure_restore_allowed(game_root)?;
            Some(acquire_run_lock(game_root)?)
        }
        StateBackupTarget::Global => None,
    };
    // Do not prune here: the snapshot being restored may be older than the
    // retention window, and its objects must survive until the restore ends.
    let pre = create_state_backup_inner(
        target,
        &format!("before restore {id}"),
        "pre-restore",
        Pruning::Keep,
    )?;
    // Applying the snapshot, removing what it does not hold and checking
    // every file is one step: whichever part fails, the state goes back to
    // the pre-restore snapshot as a whole.
    let outcome = (|| -> Result<(usize, usize), AppError> {
        let restored = apply_manifest(target, &manifest)?;
        let removed = remove_extras(target, &manifest, &pre.id)?;
        for file in manifest.files.iter().filter(|file| is_restorable(target, file))
        {
            let destination = destination_for(target, file)?;
            let actual = sha256_file(&destination)?;
            if actual != file.sha256
            {
                return Err(AppError::Tool(format!(
                    "restored file {} does not match its recorded hash",
                    destination.display()
                )));
            }
        }
        return Ok((restored, removed));
    })();
    let (restored, removed) = match outcome
    {
        Ok(counts) => counts,
        Err(err) =>
        {
            return_to_snapshot(target, &pre.id);
            return Err(err.context(format!(
                "restore state backup {id}; the state was returned to the pre-restore snapshot {}",
                pre.id
            )));
        }
    };
    return Ok(StateBackupRestoreReport {
        id: id.to_string(),
        restored,
        removed,
        pre_restore: pre.id,
    });
}

/// Move complete snapshots beyond `keep` into the backup trash and drop objects
/// no remaining snapshot references.
pub(crate) fn prune_state_backups(
    target: StateBackupTarget<'_>,
    keep: usize,
) -> Result<usize, AppError>
{
    let keep = keep.max(1);
    let mut complete = Vec::new();
    for entry in list_state_backups(target)?
    {
        if !entry.in_progress && entry.error.is_none()
        {
            complete.push(entry);
        }
    }
    if complete.len() <= keep
    {
        return Ok(0);
    }
    let scope = scope_root(target);
    let trash = scope.join("trash");
    fs::create_dir_all(&trash)?;
    let mut moved = 0usize;
    for entry in complete.iter().skip(keep)
    {
        let source = snapshot_directory(target, &entry.id);
        let destination = trash.join(&entry.id);
        if destination.exists()
        {
            let _ = fs::remove_dir_all(&destination);
        }
        fs::rename(&source, &destination)?;
        moved += 1;
    }
    gc_objects(target)?;
    return Ok(moved);
}

fn is_snapshot_due(kind: StateWriteKind) -> bool
{
    // atomic-ordering: allow: the flag only suppresses an advisory automatic snapshot; a stale read costs one skipped snapshot, never data
    if RESTORING.load(Ordering::Relaxed)
    {
        return false;
    }
    return match crate::settings::state_backup_mode()
    {
        "off" => false,
        "destructive-only" => kind == StateWriteKind::Destructive,
        _ => true,
    };
}

fn create_state_backup_inner(
    target: StateBackupTarget<'_>,
    reason: &str,
    trigger: &str,
    pruning: Pruning,
) -> Result<StateBackupEntry, AppError>
{
    let plan = plan_files(target)?;
    let digest = aggregate_digest(&plan);
    if let Some(latest) = latest_complete_manifest(target)?
        && latest.digest == digest
    {
        // The latest snapshot already holds this state, but it is only as
        // good as its objects: check and repair them from the live files, as
        // a new snapshot would, before a write (or a restore) relies on it.
        let store = object_store(target);
        for file in &plan
        {
            store.ensure(&file.source, &file.sha256)?;
        }
        return Ok(entry_from_manifest(&latest));
    }
    let id = snapshot_id();
    let directory = snapshot_directory(target, &id);
    fs::create_dir_all(&directory)?;
    let scope = scope_key(target);
    let manifest = StateBackupManifest {
        version: MANIFEST_VERSION,
        id: id.clone(),
        scope: scope.to_string(),
        game_root: game_root_string(target),
        reason: reason.to_string(),
        created_unix: unix_now(),
        trigger: trigger.to_string(),
        in_progress: true,
        files: plan
            .iter()
            .map(|file| StateBackupFile {
                scope: file.scope.clone(),
                path: file.path.clone(),
                sha256: file.sha256.clone(),
                size: file.size,
            })
            .collect(),
        digest: digest.clone(),
    };
    write_manifest(&directory, &manifest)?;
    let store = object_store(target);
    for file in &plan
    {
        store.ensure(&file.source, &file.sha256)?;
    }
    let mut complete = manifest;
    complete.in_progress = false;
    write_manifest(&directory, &complete)?;
    if let Some(keep) = pruning.keep_newest()
        && let Err(err) = prune_state_backups(target, keep)
    {
        // The snapshot the write needs is taken; pruning old ones is cleanup,
        // and one held open (Explorer, a scanner) must not refuse the write.
        log_warn!("could not prune old state backups: {err}");
    }
    return Ok(entry_from_manifest(&complete));
}
/// Move snapshot stores whose game root no longer exists into the backup
/// trash. Test fixtures and uninstalled games otherwise leave thousands of
/// tiny hash directories behind.
pub(crate) fn prune_orphan_state_backups() -> Result<usize, AppError>
{
    let base = state_backup_base();
    let games = base.join("games");
    let Ok(entries) = fs::read_dir(&games) else {
        return Ok(0);
    };
    let trash = base.join("trash").join("orphans");
    let mut moved = 0usize;
    for entry in entries.flatten()
    {
        if !entry.path().is_dir()
        {
            continue;
        }
        let root = manifest_game_root(&entry.path());
        let live = root
            .as_deref()
            .map(|root| Path::new(root).is_dir())
            .unwrap_or(false);
        if live
        {
            continue;
        }
        fs::create_dir_all(&trash)?;
        let name = entry.file_name().to_string_lossy().to_string();
        let destination = trash.join(format!("{name}-{}", unix_now()));
        fs::rename(entry.path(), destination)?;
        moved += 1;
    }
    return Ok(moved);
}

/// The game root recorded by any manifest inside a backup directory.
fn manifest_game_root(directory: &Path) -> Option<String>
{
    let children = fs::read_dir(directory).ok()?;
    for child in children.flatten()
    {
        let Ok(manifest) = read_manifest(&child.path()) else {
            continue;
        };
        if manifest.game_root.is_some()
        {
            return manifest.game_root;
        }
    }
    return None;
}

fn apply_manifest(
    target: StateBackupTarget<'_>,
    manifest: &StateBackupManifest,
) -> Result<usize, AppError>
{
    let mut restored = 0usize;
    for file in manifest.files.iter().filter(|file| is_restorable(target, file))
    {
        apply_file(target, file)?;
        restored += 1;
    }
    return Ok(restored);
}

/// Whether a snapshot's file is put back by a restore. A snapshot taken before
/// a path was excluded from backups can still hold it; such a file describes
/// the game folder or a live process, not a setting, and is left as it is.
fn is_restorable(target: StateBackupTarget<'_>, file: &StateBackupFile) -> bool
{
    let StateBackupTarget::Game(game_root) = target else {
        return true;
    };
    let Ok(destination) = game_snapshot_destination(game_root, file) else {
        return true;
    };
    let state = state_directory(game_root);
    let blocked_folder = destination
        .parent()
        .is_some_and(|parent| parent != state && is_blocked_directory(parent, &state));
    return !blocked_folder && !is_blocked_file(&destination, &state);
}

/// Put the state back to a snapshot after a failed restore: every file it
/// holds is written back (one that fails does not stop the rest), and the
/// files it does not hold, which the failed restore wrote, are removed.
fn return_to_snapshot(target: StateBackupTarget<'_>, id: &str)
{
    let snapshot = snapshot_directory(target, id);
    let manifest = match read_manifest(&snapshot)
    {
        Ok(manifest) => manifest,
        Err(err) =>
        {
            log_warn!("could not read the pre-restore snapshot {id}: {err}");
            return;
        }
    };
    for file in &manifest.files
    {
        if let Err(err) = apply_file(target, file)
        {
            log_warn!("could not return {} to the pre-restore snapshot {id}: {err}", file.path);
        }
    }
    if let Err(err) = remove_extras(target, &manifest, id)
    {
        log_warn!("could not remove files the failed restore wrote: {err}");
    }
}

fn remove_extras(
    target: StateBackupTarget<'_>,
    manifest: &StateBackupManifest,
    pre_restore_id: &str,
) -> Result<usize, AppError>
{
    let expected: BTreeSet<String> = manifest
        .files
        .iter()
        .map(|file| format!("{}:{}", file.scope, file.path))
        .collect();
    let current = plan_files(target)?;
    let extras: Vec<&PlannedFile> = current
        .iter()
        .filter(|file| !expected.contains(&format!("{}:{}", file.scope, file.path)))
        .collect();
    match target
    {
        StateBackupTarget::Game(game_root) =>
        {
            let paths: Vec<PathBuf> = extras.iter().map(|file| file.source.clone()).collect();
            super::trash::move_paths_to_trash(game_root, "state-restore", &paths)?;
        }
        StateBackupTarget::Global =>
        {
            let removed = scope_root(target).join("removed").join(pre_restore_id);
            for extra in &extras
            {
                let destination = removed.join(&extra.path);
                if let Some(parent) = destination.parent()
                {
                    fs::create_dir_all(parent)?;
                }
                fs::rename(&extra.source, &destination)?;
            }
        }
    }
    return Ok(extras.len());
}

fn plan_files(target: StateBackupTarget<'_>) -> Result<Vec<PlannedFile>, AppError>
{
    let mut files = Vec::new();
    match target
    {
        StateBackupTarget::Game(game_root) =>
        {
            let state = state_directory(game_root);
            if state.is_dir()
            {
                collect_state_files(game_root, &state, &mut files)?;
            }
        }
        StateBackupTarget::Global =>
        {
            for (name, path) in global_paths()
            {
                if path.is_file()
                {
                    let hash = sha256_file(&path)?;
                    files.push(PlannedFile {
                        scope: "global".to_string(),
                        path: name,
                        size: fs::metadata(&path)?.len(),
                        source: path,
                        sha256: hash,
                    });
                }
            }
        }
    }
    return Ok(files);
}

fn collect_state_files(
    game_root: &Path,
    state: &Path,
    files: &mut Vec<PlannedFile>,
) -> Result<(), AppError>
{
    let mut stack = vec![state.to_path_buf()];
    while let Some(directory) = stack.pop()
    {
        let entries = fs::read_dir(&directory)?;
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.file_type().is_symlink()
            {
                continue;
            }
            if metadata.is_dir()
            {
                push_unblocked_directory(&mut stack, &path, state);
                continue;
            }
            if !metadata.is_file() || is_blocked_file(&path, state)
            {
                continue;
            }
            let relative = path
                .strip_prefix(game_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            files.push(PlannedFile {
                scope: "game".to_string(),
                path: relative,
                size: metadata.len(),
                source: path.clone(),
                sha256: sha256_file(&path)?,
            });
        }
    }
    return Ok(());
}

/// Queue a directory for the state walk unless a blocked subtree owns it.
fn push_unblocked_directory(stack: &mut Vec<PathBuf>, path: &Path, state: &Path)
{
    if !is_blocked_directory(path, state)
    {
        stack.push(path.to_path_buf());
    }
}

fn scope_root(target: StateBackupTarget<'_>) -> PathBuf
{
    let base = state_backup_base();
    return match target
    {
        StateBackupTarget::Game(game_root) => base.join("games").join(game_root_key(game_root)),
        StateBackupTarget::Global => base.join("global"),
    };
}

fn ensure_restore_allowed(game_root: &Path) -> Result<(), AppError>
{
    if crate::workspace::active_session(game_root).is_some()
    {
        return Err(AppError::Usage(
            "a managed save session is active; finish or recover it before restoring state"
                .to_string(),
        ));
    }
    let state = state_directory(game_root);
    let pending = state.join("pending-runs");
    if fs::read_dir(&pending)
        .map(|entries| entries.flatten().next().is_some())
        .unwrap_or(false)
    {
        return Err(AppError::Usage(
            "a pending game run exists; clean it up before restoring state".to_string(),
        ));
    }
    // A run prepared from the command line is in the game folder just the
    // same. Restoring would put back a deploy history without its record, and
    // gc would then prune the journal and backups its cleanup needs.
    let applied = super::gc::applied_runs(game_root);
    if !applied.is_empty()
    {
        return Err(AppError::Usage(format!(
            "a run is still applied to the game folder ({}); clean it up with `cleanup-run` before restoring state",
            applied.join(", ")
        )));
    }
    if let Some(interrupted) = crate::planning::interrupted_install(game_root)?
    {
        return Err(AppError::Usage(format!(
            "a permanent install ({}) was interrupted; run `recover` before restoring state",
            interrupted.txid
        )));
    }
    let deployments = state.join("deployments");
    if let Ok(entries) = fs::read_dir(&deployments)
    {
        for entry in entries.flatten()
        {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".building-")
            {
                return Err(AppError::Usage(
                    "an environment build is in progress; wait for it before restoring state"
                        .to_string(),
                ));
            }
        }
    }
    let batches = state.join("update").join("batches");
    if let Ok(entries) = fs::read_dir(&batches)
    {
        for entry in entries.flatten()
        {
            let Ok(text) = fs::read_to_string(entry.path()) else {
                continue;
            };
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let status = value.get("status").and_then(serde_json::Value::as_str);
            if matches!(
                status,
                Some("running" | "applying" | "rollback-running")
            )
            {
                return Err(AppError::Usage(
                    "an update batch is in progress; finish or roll it back before restoring state"
                        .to_string(),
                ));
            }
        }
    }
    return Ok(());
}

fn is_blocked_directory(path: &Path, state: &Path) -> bool
{
    let Ok(relative) = path.strip_prefix(state) else {
        return true;
    };
    let relative = relative.to_string_lossy().replace('\\', "/");
    let mut parts = relative.split('/');
    let first = parts.next().unwrap_or("");
    let second = parts.next().unwrap_or("");
    if matches!(
        first,
        "library"
            | "backups"
            | "backup-store"
            | "base-backups"
            | "bootstrap-backups"
            // What bootstrap-install put into the game folder: like a
            // journal, it describes the game, not a choice to roll back.
            | "bootstrap-installs"
            | "deployments"
            | "trash"
            | "save-backups"
            | "sessions"
            | "journals"
            | "pending-runs"
            | "cache"
            | "logs"
            | "tmp"
            | "staging"
            | "vfs-overwrite"
            | "state-backups"
            | "downloads"
    )
    {
        return true;
    }
    if first == "save-sets" && second == "objects"
    {
        return true;
    }
    if first == "update" && matches!(second, "cache" | "detections" | "checks" | "downloads")
    {
        return true;
    }
    return false;
}
fn is_blocked_file(path: &Path, state: &Path) -> bool
{
    let Ok(relative) = path.strip_prefix(state) else {
        return true;
    };
    let name = relative
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    // Lock files (run.lock, install.lock, save.lock) coordinate live processes;
    // they are never control state. Restoring one would resurrect a lock (an
    // install.lock blocks every install as "unrecovered"), and a held run.lock
    // cannot even be read on Windows.
    // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
    if name.ends_with(".log")
        || name.ends_with(".tmp")
        || name.ends_with(".lock")
        || name.contains(".staging-")
        || name.contains(".sa-tmp")
    {
        return true;
    }
    return false;
}

fn apply_file(target: StateBackupTarget<'_>, file: &StateBackupFile) -> Result<(), AppError>
{
    let object = object_store(target).object_path(&file.sha256);
    let destination = destination_for(target, file)?;
    if let Some(parent) = destination.parent()
    {
        fs::create_dir_all(parent)?;
    }
    copy_file_atomic(&object, &destination)?;
    return Ok(());
}

fn destination_for(
    target: StateBackupTarget<'_>,
    file: &StateBackupFile,
) -> Result<PathBuf, AppError>
{
    return match target
    {
        StateBackupTarget::Game(game_root) => game_snapshot_destination(game_root, file),
        StateBackupTarget::Global => global_snapshot_destination(file),
    };
}

/// Resolve a backup entry inside a game snapshot, refusing escapes.
fn game_snapshot_destination(
    game_root: &Path,
    file: &StateBackupFile,
) -> Result<PathBuf, AppError>
{
    if file.scope != "game"
    {
        return Err(AppError::Usage(format!(
            "state backup entry {} has scope {} in a game snapshot",
            file.path, file.scope
        )));
    }
    let relative = Path::new(&file.path);
    if !crate::reporting::is_contained_relative_path(&file.path)
    {
        return Err(AppError::Usage(format!(
            "state backup path escapes the game root: {}",
            file.path
        )));
    }
    return Ok(game_root.join(relative));
}

/// Resolve a backup entry inside the global state folder.
fn global_snapshot_destination(file: &StateBackupFile) -> Result<PathBuf, AppError>
{
    if file.scope != "global"
    {
        return Err(AppError::Usage(format!(
            "state backup entry {} has scope {} in a global snapshot",
            file.path, file.scope
        )));
    }
    let listed = global_paths()
        .into_iter()
        .find(|(name, _)| name == &file.path)
        .map(|(_, path)| path);
    // A per-account Steam record is listed only while it exists; a snapshot of
    // one goes back beside the others.
    let path = listed.or_else(|| {
        return is_steam_account_record_name(&file.path)
            .then(global_state_base)
            .flatten()
            .map(|base| base.join(&file.path));
    });
    let Some(path) = path else {
        return Err(AppError::Usage(format!(
            "unknown global state file in backup: {}",
            file.path
        )));
    };
    return Ok(path);
}

fn global_paths() -> Vec<(String, PathBuf)>
{
    let mut paths = Vec::new();
    if let Some(path) = crate::settings::config_file_path()
    {
        paths.push(("config.json".to_string(), path));
    }
    if let Some(path) = super::instances::instance_registry_path()
    {
        paths.push(("instances.json".to_string(), path));
    }
    if let Some(base) = global_state_base()
    {
        for name in [
            "steam-launch-options.json",
            "ui-state.json",
            "executables.json",
        ]
        {
            paths.push((name.to_string(), base.join(name)));
        }
        // One Steam launch-option record per account, beside the shared one.
        push_steam_account_records(&base, &mut paths);
    }
    return paths;
}

/// The folder holding the manager's global state files.
fn global_state_base() -> Option<PathBuf>
{
    return crate::settings::config_file_path()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .or_else(|| {
            env::var_os("APPDATA")
                .map(PathBuf::from)
                .map(|base| base.join("sa-mod-manager"))
        });
}

/// Add each per-account Steam launch-option record beside the shared one.
fn push_steam_account_records(base: &Path, paths: &mut Vec<(String, PathBuf)>)
{
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten()
    {
        let name = entry.file_name().to_string_lossy().to_string();
        if is_steam_account_record_name(&name)
        {
            paths.push((name, entry.path()));
        }
    }
}

fn state_backup_base() -> PathBuf
{
    if let Ok(value) = env::var("SA_MOD_MANAGER_STATE_BACKUP_ROOT")
        && !value.trim().is_empty()
    {
        return PathBuf::from(value);
    }
    #[cfg(test)]
    {
        // Unit tests create throwaway game roots constantly; never write their
        // snapshots into the user's real backup store, and leave no folder
        // behind once the process exits.
        let root = env::temp_dir().join(format!(
            "samm-state-backups-unit-{}",
            std::process::id()
        ));
        crate::test_support::remove_at_exit(&root);
        return root;
    }
    #[cfg(not(test))]
    return env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(env::temp_dir)
        .join("sa-mod-manager")
        .join("state-backups");
}

/// A per-account Steam launch-option record's file name. A snapshot of one
/// is restorable even after the account's current record is gone.
fn is_steam_account_record_name(name: &str) -> bool
{
    return name
        .strip_prefix(super::steam_intercept::STEAM_RECORD_PREFIX)
        .and_then(|rest| rest.strip_suffix(".json"))
        .is_some_and(|account| !account.is_empty() && account == safe_name(account));
}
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
}
