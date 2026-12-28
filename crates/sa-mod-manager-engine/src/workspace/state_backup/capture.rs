//! Taking a snapshot: the automatic pre-write triggers, reuse of an unchanged latest snapshot, and writing its objects.

use super::super::content_identity::sha256_bytes;
use std::sync::atomic::{AtomicU64, Ordering};
use super::{log_warn, Path, StateWriteKind, AppError, StateBackupTarget, StateBackupEntry, RESTORING, plan_files, latest_complete_manifest, object_store, entry_from_manifest, snapshot_directory, fs, scope_key, StateBackupManifest, MANIFEST_VERSION, game_root_string, unix_now, StateBackupFile, write_manifest, prune_state_backups, PlannedFile, SystemTime, UNIX_EPOCH};
use super::super::ContentStore;

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Snapshot before a game-state write when the configured mode asks for it.
pub fn before_game_state_write(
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
pub fn before_global_state_write(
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

pub fn create_state_backup(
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

/// Whether a new state backup also prunes older ones, and how many it keeps.
#[derive(Clone, Copy)]
pub(super) enum Pruning
{
    KeepNewest(usize),
    Keep,
}

impl Pruning
{
    pub(super) fn keep_newest(self) -> Option<usize>
    {
        return match self
        {
            Pruning::KeepNewest(count) => Some(count),
            Pruning::Keep => None,
        };
    }
}

pub(super) fn is_snapshot_due(kind: StateWriteKind) -> bool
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

pub(super) fn create_state_backup_inner(
    target: StateBackupTarget<'_>,
    reason: &str,
    trigger: &str,
    pruning: Pruning,
) -> Result<StateBackupEntry, AppError>
{
    let plan = plan_files(target)?;
    let planned: Vec<StateBackupFile> = plan.iter().map(PlannedFile::as_backup_file).collect();
    let digest = aggregate_digest(&planned);
    let store = object_store(target);
    if let Some(latest) = latest_complete_manifest(target)?
        && latest.digest == digest
        && plan.iter().all(|file| return store.holds_intact(&file.sha256))
    {
        // The latest snapshot already holds this state and its objects are
        // whole. A damaged object falls through to a new snapshot, which
        // copies the live file again and so repairs the object as well.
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
        files: planned,
        digest,
    };
    write_manifest(&directory, &manifest)?;
    let captured = capture_files(&store, &plan)?;
    let mut complete = manifest;
    complete.digest = aggregate_digest(&captured);
    complete.files = captured;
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

/// Copy each planned file into the store and say what was copied.
///
/// The state folder is live: another copy of the manager (the window, a
/// command, a launch from Steam) may rewrite a file between the walk that
/// planned the snapshot and the copy here, or remove it. Each entry records
/// the file as it was copied, so the snapshot is true to its objects instead
/// of failing the write it guards; a file gone by then is not in it.
///
/// Most of the state is as it was at the last snapshot, and there is one before every
/// write: a file that nothing wrote since it was hashed, and whose object the store
/// holds whole, is not copied once more. Copying all of it took seconds for one
/// switched mod.
pub(super) fn capture_files(
    store: &ContentStore,
    plan: &[PlannedFile],
) -> Result<Vec<StateBackupFile>, AppError>
{
    let mut captured = Vec::with_capacity(plan.len());
    for file in plan
    {
        if store.holds_intact(&file.sha256) && file.is_as_planned()
        {
            captured.push(file.as_backup_file());
            continue;
        }
        match store.capture(&file.source)
        {
            Ok(object) => captured.push(StateBackupFile {
                scope: file.scope.clone(),
                path: file.path.clone(),
                sha256: object.sha256,
                size: object.size,
            }),
            Err(_) if !file.source.exists() => continue,
            Err(err) => return Err(err),
        }
    }
    return Ok(captured);
}

pub(super) fn aggregate_digest(files: &[StateBackupFile]) -> String
{
    let mut lines: Vec<String> = files
        .iter()
        .map(|file| format!("{}|{}|{}", file.scope, file.path, file.sha256))
        .collect();
    lines.sort();
    return sha256_bytes(lines.join("\n").as_bytes());
}

pub(super) fn snapshot_id() -> String
{
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    // atomic-ordering: allow: the counter only makes names unique within this process; it publishes no other memory, so no ordering is needed
    let sequence = SNAPSHOT_COUNTER.fetch_add(1, Ordering::Relaxed);
    return format!("{:020}-{}-{sequence:03}", nanos, std::process::id());
}
