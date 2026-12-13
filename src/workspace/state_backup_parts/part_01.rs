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
