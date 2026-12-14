use crate::prelude::*;

/// A journal line's third field carries the backup hash; previews cap at 120.
const HASH_FIELD_INDEX: usize = 2;
/// Where a `backup=` record marks a read-only original.
const READ_ONLY_FIELD_INDEX: usize = 3;
const PREVIEW_CHARS: usize = 120;

use super::copy_journal::{BACKUP_READ_ONLY_MARKER, DIRECTORIES_JOURNALED, GAME_ROOT_RECORD, file_hash, temporary_sibling};

/// Upper bound on a rollback journal's size. One line per installed file plus a
/// small header; 64 MiB covers installs with millions of files while refusing a
/// pathological/corrupt journal instead of reading it whole into memory.
const MAX_JOURNAL_BYTES: u64 = 64 * 1024 * 1024;
const BACKUP_JOURNAL_FIELD_COUNT: usize = 2;
const COPY_JOURNAL_FIELD_COUNT: usize = 3;
/// The record a finished rollback appends to its journal. A journal rolls back
/// once: its records keep matching any later run that deploys the same files,
/// so rolling it back again would undo that run and put this run's older
/// originals over the current ones.
const ROLLED_BACK_RECORD: &str = "rolled_back=";

/// Optional rollback behavior. `keep_modloader_ini` leaves the current
/// `modloader/modloader.ini` untouched while restoring everything else; useful
/// when ModLoader or the user rewrote the ini after the run and those edits
/// should survive cleanup.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RollbackOptions
{
    pub(crate) keep_modloader_ini: bool,
    pub(crate) changed_files: ChangedFiles,
}

impl RollbackOptions
{
    /// How a run is cleaned up once the game has been played on it: the game
    /// and its mods rewrite their own settings while they run.
    pub(crate) fn after_play() -> Self
    {
        return Self {
            keep_modloader_ini: false,
            changed_files: ChangedFiles::KeepInTrash,
        };
    }

    /// How `cleanup-run` rolls a journal back: a run's as after play, keeping
    /// what the game changed in the trash; any other (a permanent install
    /// given there by mistake) as `rollback` does, refusing a file changed
    /// since, which an install or an edit since owns.
    pub(crate) fn for_cleanup(journal_path: &Path) -> Self
    {
        if is_run_journal(journal_path)
        {
            return Self::after_play();
        }
        return Self::default();
    }
}

/// What a rollback does with a destination whose bytes changed after the
/// transaction wrote it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ChangedFiles
{
    /// Refuse the whole rollback: something installed or edited since owns
    /// the file now. A permanent install rolls back this way.
    #[default]
    Refuse,
    /// Copy the changed bytes to the trash, then restore. A run is temporary,
    /// and a CLEO script's ini, ReShade's preset or ENB's enbseries.ini is
    /// rewritten while the game plays; refusing left the run in the game.
    KeepInTrash,
}

/// The trash kind of the files a run cleanup keeps.
const CHANGED_FILES_TRASH_KIND: &str = "run-changes";

pub(crate) fn rollback_journal(journal_path: &Path, game_root: &Path) -> Result<(), AppError>
{
    return rollback_journal_with_options(journal_path, game_root, RollbackOptions::default());
}

pub(crate) fn rollback_journal_with_options(
    journal_path: &Path,
    game_root: &Path,
    options: RollbackOptions,
) -> Result<(), AppError>
{
    crate::logging::open_for_game_root(game_root);
    ensure_journal_allowed(game_root, journal_path)?;
    let content = read_capped(journal_path, MAX_JOURNAL_BYTES)
        .with_context(|| format!("read rollback journal {}", journal_path.display()))?;
    // Checked before the records are parsed: the marker is written last, so
    // even a journal whose final record was torn is already restored.
    if is_journal_already_rolled_back(&content)
    {
        log_info!("already rolled back, nothing to restore: {}", journal_path.display());
        // The rollback that marked it records itself in the deploy history
        // only afterwards, and a failure there is only warned about. Until it
        // is recorded the history holds the run as applied, and installs,
        // adopt, baselines and state restores refuse, pointing here.
        if super::deploy_history::is_recorded_as_applied(game_root, journal_path)
            && let Err(err) = crate::planning::record_deploy_event(game_root, "rolled-back", "", journal_path)
        {
            log_warn!("could not record deploy history: {err}");
        }
        return Ok(());
    }
    // Runs are cleaned up newest first. A run stacked on this one replaced
    // its files, or counts on them without a record: a file this transaction
    // already deployed identically is skipped, not journaled. Taking them
    // out from under it would leave it recorded as applied over files it
    // no longer has.
    let later = super::deploy_history::applied_runs_after(game_root, journal_path);
    if !later.is_empty()
    {
        let (runs, state) = if later.len() == 1
        {
            ("run", "was prepared after this one and is still applied")
        }
        else
        {
            ("runs", "were prepared after this one and are still applied")
        };
        return Err(AppError::Usage(format!(
            "cannot roll back {}: {runs} {} {state} and may rely on or have replaced its files: clean up the later runs first, newest first",
            journal_path.display(),
            later.join(", ")
        )));
    }
    let rollback = parse_rollback_journal(&content, game_root)?;
    let mut skipped = KeptDestinations::default();
    if options.keep_modloader_ini
    {
        skipped.keep(&game_root.join("modloader").join("modloader.ini"));
    }

    // A destination whose bytes differ from what this transaction wrote is
    // collected, not refused at once: the options decide what becomes of it.
    let mut changed = Vec::new();
    preflight_new_files(game_root, &rollback.new_files, &skipped, &mut changed)?;
    preflight_backups(game_root, &rollback.backups, &skipped, &mut changed)?;
    settle_changed_destinations(game_root, &changed, options.changed_files)?;

    apply_rollback_actions(game_root, &rollback, &skipped)?;
    // Before the created directories go: a staged copy would keep one.
    remove_staged_copies(&rollback);
    if rollback.directories_journaled
    {
        remove_created_directories(game_root, &rollback.created_directories);
    }
    // The folder is restored either way; without the marker a later rollback
    // of this journal is only as guarded as before, so say so and go on.
    if let Err(err) = mark_journal_rolled_back(journal_path, &content)
    {
        log_warn!(
            "could not mark {} as rolled back; do not clean it up again after another run: {err}",
            journal_path.display()
        );
    }

    log_info!("rollback complete: {}", journal_path.display());
    if let Err(err) = crate::planning::record_deploy_event(game_root, "rolled-back", "", journal_path)
    {
        log_warn!("could not record deploy history: {err}");
    }
    return Ok(());
}

fn ensure_journal_allowed(game_root: &Path, journal_path: &Path) -> Result<(), AppError>
{
    let journals_root = state_directory(game_root).join("journals");
    let root = journals_root
        .canonicalize()
        .with_context(|| format!("resolve journals directory {}", journals_root.display()))?;
    let journal = journal_path
        .canonicalize()
        .with_context(|| format!("resolve journal path {}", journal_path.display()))?;
    return if journal.starts_with(&root)
    {
        Ok(())
    }
    else
    {
        Err(AppError::Usage(format!(
            "journal must be under manager journals: {}",
            journals_root.display()
        )))
    };
}

/// Destinations a rollback leaves as they are. A journal names a file by the
/// spelling its writer used (a mod's own `ModLoader/` folder, the game root as
/// the run was given it), so a kept file is matched by its identity, not by
/// one exact path.
#[derive(Default)]
struct KeptDestinations
{
    identities: BTreeSet<String>,
}

impl KeptDestinations
{
    fn keep(&mut self, dest: &Path)
    {
        self.identities.insert(kept_identity(dest));
    }

    fn has_identity(&self, dest: &Path) -> bool
    {
        return self.identities.contains(&kept_identity(dest));
    }
}

enum RollbackAction
{
    Backup(usize),
    NewFile(usize),
}

struct BackupEntry
{
    dest: PathBuf,
    backup: PathBuf,
    backup_hash: Option<String>,
    copied_hash: Option<String>,
    /// The original was read-only; rollback marks it read-only again.
    read_only: bool,
}

struct NewFileEntry
{
    dest: PathBuf,
    copied_hash: Option<String>,
}

fn preflight_new_files(
    game_root: &Path,
    new_files: &[NewFileEntry],
    skipped: &KeptDestinations,
    changed: &mut Vec<ChangedDestination>,
) -> Result<(), AppError>
{
    for new_file in new_files
    {
        if skipped.has_identity(&new_file.dest)
        {
            continue;
        }
        ensure_destination_allowed(game_root, &new_file.dest)?;
        let change = changed_destination(&new_file.dest, new_file.copied_hash.as_deref())?;
        changed.extend(change);
    }
    return Ok(());
}

fn preflight_backups(
    game_root: &Path,
    backups: &[BackupEntry],
    skipped: &KeptDestinations,
    changed: &mut Vec<ChangedDestination>,
) -> Result<(), AppError>
{
    for backup in backups
    {
        if skipped.has_identity(&backup.dest)
        {
            continue;
        }
        ensure_destination_allowed(game_root, &backup.dest)?;
        ensure_backup_allowed(game_root, &backup.backup)?;
        if !backup.backup.exists()
        {
            return Err(AppError::Usage(format!(
                "missing backup for rollback: {}",
                backup.backup.display()
            )));
        }
        // The destination may already hold the original bytes even though the
        // run copied over them (or a later process restored them). In that case
        // the restore is a no-op, so the recorded post-copy hash must not abort
        // the rollback; check the original first, then the post-copy hash.
        if destination_already_matches_backup(&backup.dest, backup.backup_hash.as_deref())?
        {
            continue;
        }
        let change = changed_destination(&backup.dest, backup.copied_hash.as_deref())?;
        changed.extend(change);
        ensure_backup_hash_matches(&backup.backup, backup.backup_hash.as_deref())?;
    }
    return Ok(());
}

/// Whether `dest` already holds the bytes its first backup recorded. Used to
/// skip a restore that would write an intermediate backup over the original
/// (or fail on that intermediate's hash) when the final copy already restored
/// the base file.
fn destination_already_matches_backup(dest: &Path, expected: Option<&str>) -> Result<bool, AppError>
{
    let Some(expected) = expected else {
        return Ok(false);
    };
    if !dest.exists()
    {
        return Ok(false);
    }
    return Ok(file_hash(dest)? == expected);
}

/// A destination whose bytes differ from the hash the transaction recorded
/// after writing it.
struct ChangedDestination
{
    dest: PathBuf,
    expected: String,
    actual: String,
}

/// Decide what becomes of the destinations that changed after the transaction
/// wrote them. Refusing names the first. Keeping copies their current bytes
/// into one trash batch before the rollback replaces or removes them, so
/// nothing the game or the player saved in them is lost.
fn settle_changed_destinations(
    game_root: &Path,
    changed: &[ChangedDestination],
    policy: ChangedFiles,
) -> Result<(), AppError>
{
    let Some(first) = changed.first() else {
        return Ok(());
    };
    if policy == ChangedFiles::Refuse
    {
        return Err(AppError::Usage(format!(
            "rollback conflict: {} changed after this transaction (expected {}, found {})",
            first.dest.display(),
            first.expected,
            first.actual
        )));
    }
    let paths: Vec<PathBuf> = changed.iter().map(|change| change.dest.clone()).collect();
    let batch = crate::workspace::copy_paths_to_trash(game_root, CHANGED_FILES_TRASH_KIND, &paths)?;
    if let Some(batch) = batch
    {
        log_warn!(
            "kept {} file(s) changed since the run deployed them in the trash ({}); `trash restore` brings them back",
            paths.len(),
            batch.display()
        );
    }
    return Ok(());
}

/// Remove the staged copies (`<dest>.sa-tmp`) a transaction killed mid-copy
/// left beside its destinations: a partial file in the game folder nothing
/// else ever removes. Every destination is journaled before its copy starts,
/// so the journal names each place one can be.
fn remove_staged_copies(rollback: &RollbackJournal)
{
    let destinations = rollback
        .backups
        .iter()
        .map(|backup| &backup.dest)
        .chain(rollback.new_files.iter().map(|new_file| &new_file.dest));
    for dest in destinations
    {
        let staged = temporary_sibling(dest);
        if staged.is_file()
            && let Err(err) = fs::remove_file(&staged)
        {
            log_warn!("could not remove the staged copy {}: {err}", staged.display());
        }
    }
}

/// Append the rolled-back record, synced. A torn final record is ended first
/// so the marker stands on its own line; rollback never parses the records of
/// a marked journal, so ending the torn line cannot make it act on it.
fn mark_journal_rolled_back(journal_path: &Path, content: &str) -> Result<(), AppError>
{
    let mut journal = fs::OpenOptions::new()
        .append(true)
        .open(journal_path)
        .with_context(|| format!("open rollback journal {}", journal_path.display()))?;
    let separator = if content.is_empty() || content.ends_with('\n') { "" } else { "\n" };
    writeln!(journal, "{separator}{ROLLED_BACK_RECORD}{}", unix_now())
        .with_context(|| format!("write rollback journal {}", journal_path.display()))?;
    journal
        .sync_all()
        .with_context(|| format!("sync rollback journal {}", journal_path.display()))?;
    return Ok(());
}

/// Whether a journal carries the record a finished rollback appends to it.
pub(crate) fn is_journal_already_rolled_back(content: &str) -> bool
{
    return content.lines().any(|line| line.starts_with(ROLLED_BACK_RECORD));
}

fn kept_identity(dest: &Path) -> String
{
    let absolute = std::path::absolute(dest).unwrap_or_else(|_| dest.to_path_buf());
    return destination_identity(&absolute);
}

/// The identity rollback uses for a destination path: forward slashes and
/// lowercase, matching the case-insensitive file systems the supported games
/// run on. NTFS folds case beyond ASCII (`Ä`/`ä`, Cyrillic), so the fold is
/// Unicode: two spellings of one file must be one identity, or the first
/// spelling's stale hash reads as a conflict.
fn destination_identity(path: &Path) -> String
{
    return path
        .to_string_lossy()
        .replace('\\', "/")
        .to_lowercase();
}
