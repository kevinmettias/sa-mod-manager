//! Journaled copy of an install-root tree, fanned out across copy workers.

// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use super::{log_warn, log_debug, Path, SharedJournal, CopyPolicy, PathBuf, AppError, CopyJournalContext, ensure_no_reparse_points, apply_single_file_with_journal, collect_files_recursive, prepare_destination_dirs, DestinationPlan, JournalContext, install_root_relative, RootShape, protected_file_kind, Write, escape_value, should_skip_file, has_destination_winner_allowance, destination_is_identical, journal_destination_state, sync_shared_journal, write_copy_line};
use super::deployment::{DeployAction, DeploymentExecution, copy_or_link_and_hash};
use super::ledger::{DeploymentLedger, OwedArchiveEdit};

/// Cap on concurrent copy workers: file I/O saturates well before high thread
/// counts, so staying modest avoids disk thrashing.
pub(super) const MAX_COPY_WORKERS: usize = 8;

#[cfg(test)]
pub(super) const PARALLEL_COPY_TEST_FILE_COUNT: usize = 40;

#[cfg(test)]
pub(super) const PARALLEL_COPY_TEST_NESTING_MODULUS: usize = 2;

#[derive(Clone, Copy)]
pub(super) struct CopyFileContext<'paths, 'journal_file>
{
    pub(super) source_abs: &'paths Path,
    pub(super) target_root: &'paths Path,
    pub(super) game_root: &'paths Path,
    pub(super) backup_root: &'paths Path,
    pub(super) journal: &'paths SharedJournal<'journal_file>,
    pub(super) policy: Option<&'paths CopyPolicy<'paths>>,
    pub(super) deployment: &'paths DeploymentExecution,
    pub(super) ledger: &'paths DeploymentLedger,
    /// Archive edits this tree asks for, each with the mod file it came from.
    /// They are owed once every file of the tree is copied, because the tree
    /// itself may bring the archive.
    pub(super) archive_edits: &'paths Mutex<Vec<(PathBuf, OwedArchiveEdit)>>,
}

pub(super) struct CopyWorkerState<'a>
{
    pub(super) files: &'a [PathBuf],
    pub(super) next: &'a AtomicUsize,
    pub(super) first_error: &'a Mutex<Option<AppError>>,
}

/// As [`apply_copy_tree_with_journal_and_policy`], for a tree no mod owns.
#[cfg(test)]
pub(in crate::planning) fn apply_copy_tree_with_journal(
    source_abs: &Path,
    target_root: &Path,
    context: &mut CopyJournalContext,
) -> Result<(), AppError>
{
    return apply_copy_tree_with_journal_and_policy(source_abs, target_root, context, None);
}

/// Journaled tree copy with optional profile policy: skip patterns and
/// per-destination winners (the losing mod's copy of a file is skipped).
pub(in crate::planning) fn apply_copy_tree_with_journal_and_policy(
    source_abs: &Path,
    target_root: &Path,
    context: &mut CopyJournalContext,
    policy: Option<&CopyPolicy<'_>>,
) -> Result<(), AppError>
{
    // A source tree with a symlink/junction could read from or write through a
    // path outside the package; refuse before any destination is prepared.
    ensure_no_reparse_points(source_abs)?;
    // A single-file install root (for example a root-level `.asi` like Spread
    // Fix) is not a tree: `read_dir` on it would fail with Windows os error 267.
    // Copy the file into the target directory under its own name instead.
    if source_abs.is_file()
    {
        return apply_single_file_with_journal(source_abs, target_root, context, policy);
    }
    let files = collect_files_recursive(source_abs)?;
    let game_root = context.game_root;
    let backup_root = context.backup_root;
    // Validate and create every distinct destination directory once, up front, so
    // the per-file hot loop below no longer canonicalizes the game root or
    // create_dir_all's a shared parent for each file. Validating here also fails
    // fast before any bytes are written if a destination would escape the root.
    prepare_destination_dirs(
        DestinationPlan { source_abs, target_root, files: &files },
        JournalContext { game_root, journal: &mut *context.journal },
    )?;
    let archive_edits: Mutex<Vec<(PathBuf, OwedArchiveEdit)>> = Mutex::new(Vec::new());
    let journal: SharedJournal = Mutex::new(&mut *context.journal);
    let copy_context = CopyFileContext {
        source_abs,
        target_root,
        game_root,
        backup_root,
        journal: &journal,
        policy,
        deployment: &context.deployment,
        ledger: context.ledger,
        archive_edits: &archive_edits,
    };
    copy_files(&files, copy_context)?;

    // In file order, whichever worker met each file first.
    let mut edits = archive_edits.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner());
    edits.sort_by(|(left, _), (right, _)| return left.cmp(right));
    for (_, edit) in edits
    {
        context.ledger.owe(edit);
    }
    return Ok(());
}

/// Deploy every file of the tree, on several threads when there are several.
fn copy_files(files: &[PathBuf], context: CopyFileContext<'_, '_>) -> Result<(), AppError>
{
    let workers = worker_count(files.len());
    if workers <= 1
    {
        for file in files
        {
            apply_copy_file(file, context)?;
        }
        return Ok(());
    }

    // Files within one source tree have distinct destinations, so copying them
    // concurrently cannot race, and rollback (reverse-order, per distinct path)
    // stays correct regardless of the order their journal lines interleave.
    let next = AtomicUsize::new(0);
    let first_error: Mutex<Option<AppError>> = Mutex::new(None);
    // A hold answers only the thread that took it, so each worker takes the
    // caller's: every file is judged by the same package rules and answers.
    let operation = crate::planning::HeldOperation::of_this_thread();
    std::thread::scope(|scope| {
        for _ in 0..workers
        {
            scope.spawn(|| {
                let _operation = operation.hold();
                copy_worker(
                    CopyWorkerState {
                        files,
                        next: &next,
                        first_error: &first_error,
                    },
                    context,
                );
            });
        }
    });
    return match first_error
        .into_inner()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
    {
        Some(err) => Err(err),
        None => Ok(()),
    };
}

pub(super) fn worker_count(file_count: usize) -> usize
{
    if file_count <= 1
    {
        return 1;
    }
    let cpus = std::thread::available_parallelism()
        .map(|count| count.get())
        .unwrap_or(1);
    return cpus.clamp(1, MAX_COPY_WORKERS).min(file_count);
}

pub(super) fn copy_worker(state: CopyWorkerState<'_>, context: CopyFileContext<'_, '_>)
{
    // unbounded-loop: allow: worker stops when another worker records an error or the shared index exhausts the file list
    loop
    {
        if state
            .first_error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_some()
        {
            break;
        }
        // atomic-ordering: allow: worker index allocation needs uniqueness, not memory synchronization
        let idx = state.next.fetch_add(1, Ordering::Relaxed);
        let Some(file) = state.files.get(idx) else {
            break;
        };
        if let Err(err) = apply_copy_file(file, context)
        {
            let mut slot = state
                .first_error
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if slot.is_none()
            {
                *slot = Some(err);
            }
            break;
        }
    }
}

pub(super) fn apply_copy_file(file: &Path, context: CopyFileContext<'_, '_>) -> Result<(), AppError>
{
    let relative_path = install_root_relative(file, context.source_abs, RootShape::Tree);
    // The destination directory was created and validated by
    // `prepare_destination_dirs` before this loop, so the containment check and
    // directory creation are intentionally not repeated per file here.
    let dest = context.target_root.join(&relative_path);
    if let Some(kind) = protected_file_kind(file, &dest, context.game_root)?
    {
        let relative = relative_path.to_string_lossy().replace('\\', "/");
        let mut journal = context
            .journal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(
            journal,
            "{}={}|{}",
            kind.journal_prefix(),
            escape_value(&relative),
            escape_value(&dest.display().to_string())
        )?;
        drop(journal);
        log_warn!(
            "blocked {} file {relative}; {}",
            kind.label(),
            kind.remedy()
        );
        return Ok(());
    }
    if let Some(policy) = context.policy
        && should_skip_file(policy.skip, dest.strip_prefix(context.game_root).unwrap_or(&dest))
    {
        let relative = relative_path.to_string_lossy().replace('\\', "/");
        let mut journal = context
            .journal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(journal, "skip_file={}", escape_value(&relative))?;
        drop(journal);
        log_debug!("skipped by profile skip_files: {relative}");
        return Ok(());
    }
    if let Some(policy) = context.policy
        && !has_destination_winner_allowance(policy, &dest, context.game_root)
    {
        let relative = dest
            .strip_prefix(context.game_root)
            .unwrap_or(&dest)
            .to_string_lossy()
            .replace('\\', "/");
        let mut journal = context
            .journal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(
            journal,
            "skip_winner={}|{}",
            escape_value(&relative),
            escape_value(policy.mod_id)
        )?;
        drop(journal);
        log_debug!("skipped {relative}: another mod is the chosen winner");
        return Ok(());
    }
    let mod_id = context.policy.map(|policy| policy.mod_id).unwrap_or("");
    let relative_dest = dest
        .strip_prefix(context.game_root)
        .unwrap_or(&dest)
        .to_path_buf();
    let action = context.deployment.resolve_action(
        context.game_root,
        context.source_abs,
        &relative_path,
        &relative_dest,
        mod_id,
    )?;
    if action == DeployAction::Skip
    {
        let relative = relative_path.to_string_lossy().replace('\\', "/");
        let mut journal = context
            .journal
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        writeln!(journal, "strategy_skip={}", escape_value(&relative))?;
        drop(journal);
        log_debug!("skipped by deployment strategy: {relative}");
        return Ok(());
    }
    if let DeployAction::ArchiveReplace(edit) = action
    {
        context
            .archive_edits
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .push((
                file.to_path_buf(),
                OwedArchiveEdit { mod_id: mod_id.to_string(), target: relative_dest, edit },
            ));
        return Ok(());
    }
    context.ledger.forget_archive(&relative_dest);
    if destination_is_identical(file, &dest, context.game_root)?
    {
        log_debug!("kept identical: {}", dest.display());
        return Ok(());
    }
    journal_destination_state(
        &dest,
        context.game_root,
        context.backup_root,
        context.journal,
        context.ledger,
    )?;
    // Force the backup/new journal record to durable storage *before* the destructive
    // copy below, so a crash can never leave an overwritten game file with no
    // recoverable journal entry.
    sync_shared_journal(context.journal)?;
    // The copied content equals the source, so its hash is the source's — avoiding
    // a re-read of dest. Link deployments hardlink with a copy fallback.
    let copied_hash = copy_or_link_and_hash(file, &dest, action == DeployAction::Link)?;
    write_copy_line(context.journal, file, &dest, &copied_hash)?;
    return Ok(());
}
