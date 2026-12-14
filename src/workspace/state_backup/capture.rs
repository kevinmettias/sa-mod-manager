//! Taking a snapshot: the automatic pre-write triggers, reuse of an unchanged latest snapshot, and writing its objects.

use super::super::content_identity::sha256_bytes;
use std::sync::atomic::{AtomicU64, Ordering};
use super::{log_warn, Path, StateWriteKind, AppError, StateBackupTarget, StateBackupEntry, RESTORING, plan_files, latest_complete_manifest, object_store, entry_from_manifest, snapshot_directory, fs, scope_key, StateBackupManifest, MANIFEST_VERSION, game_root_string, unix_now, StateBackupFile, write_manifest, prune_state_backups, PlannedFile, SystemTime, UNIX_EPOCH};

// scope: allow: the counter only makes generated names unique within this process and carries no other state
pub(super) static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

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

pub(super) fn aggregate_digest(files: &[PlannedFile]) -> String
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
