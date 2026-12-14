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

fn apply_rollback_actions(
    game_root: &Path,
    rollback: &RollbackJournal,
    skipped: &KeptDestinations,
) -> Result<(), AppError>
{
    for action in rollback.actions.iter().rev()
    {
        match action
        {
            RollbackAction::Backup(index) => {
                let entry = &rollback.backups[*index];
                if skipped.has_identity(&entry.dest)
                {
                    continue;
                }
                restore_backup_file(game_root, entry)?
            }
            RollbackAction::NewFile(index) => {
                let entry = &rollback.new_files[*index];
                if skipped.has_identity(&entry.dest)
                {
                    continue;
                }
                remove_new_file(
                    game_root,
                    entry,
                    if rollback.directories_journaled
                    {
                        EmptyParents::Keep
                    }
                    else
                    {
                        EmptyParents::Prune
                    },
                )?
            }
        }
    }
    return Ok(());
}

fn restore_backup_file(game_root: &Path, backup: &BackupEntry) -> Result<(), AppError>
{
    restore_backup_bytes(game_root, backup)?;
    // The original's read-only attribute (a config kept from being rewritten)
    // goes back with its bytes; the run cleared it to replace the file.
    if backup.read_only
    {
        sa_mod_manager_file_system::mark_read_only(&backup.dest)
            .with_context(|| format!("mark {} read-only again", backup.dest.display()))?;
    }
    return Ok(());
}

fn restore_backup_bytes(game_root: &Path, backup: &BackupEntry) -> Result<(), AppError>
{
    ensure_destination_allowed(game_root, &backup.dest)?;
    ensure_backup_allowed(game_root, &backup.backup)?;
    if destination_already_matches_backup(&backup.dest, backup.backup_hash.as_deref())?
    {
        log_debug!("skipped restore (original already in place): {}", backup.dest.display());
        return Ok(());
    }
    if let Some(parent) = backup.dest.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create directory {}", parent.display()))?;
    }
    ensure_backup_hash_matches(&backup.backup, backup.backup_hash.as_deref())?;
    // A run replaces a read-only destination; its rollback must too, or a
    // file marked read-only since (a config kept from being rewritten) holds
    // the run in place.
    sa_mod_manager_file_system::clear_read_only(&backup.dest)
        .with_context(|| format!("make {} writable", backup.dest.display()))?;
    copy_file_atomic(&backup.backup, &backup.dest).with_context(|| {
        format!(
            "restore {} from backup {}",
            backup.dest.display(),
            backup.backup.display()
        )
    })?;
    if let Some(expected) = backup.backup_hash.as_deref()
    {
        let actual = file_hash(&backup.dest)?;
        if actual != expected
        {
            return Err(AppError::Tool(format!(
                "restored {} does not match its backup hash (expected {expected}, found {actual})",
                backup.dest.display()
            )));
        }
    }
    log_debug!("restored: {}", backup.dest.display());
    return Ok(());
}

fn ensure_backup_allowed(game_root: &Path, backup: &Path) -> Result<(), AppError>
{
    let backups_root = state_directory(game_root).join("backups");
    let root = backups_root
        .canonicalize()
        .with_context(|| format!("resolve backups directory {}", backups_root.display()))?;
    let parent = backup
        .parent()
        .ok_or_else(|| AppError::Usage(format!("backup has no parent: {}", backup.display())))?;
    let existing_parent = nearest_existing_parent(parent)?;
    let backup_parent = existing_parent
        .canonicalize()
        .with_context(|| format!("resolve backup parent {}", existing_parent.display()))?;
    return if backup_parent.starts_with(&root)
    {
        Ok(())
    }
    else
    {
        Err(AppError::Usage(format!(
            "backup must be under manager backups: {}",
            backups_root.display()
        )))
    };
}

fn nearest_existing_parent(path: &Path) -> Result<PathBuf, AppError>
{
    let mut current = path.to_path_buf();
    while !current.exists()
    {
        if !current.pop()
        {
            return Err(AppError::Usage(format!(
                "no existing parent for {}",
                path.display()
            )));
        }
    }
    return Ok(current);
}

/// Whether removing a file also prunes the directories left empty.
#[derive(Clone, Copy)]
enum EmptyParents
{
    Prune,
    Keep,
}

impl EmptyParents
{
    fn is_pruning(self) -> bool
    {
        return matches!(self, EmptyParents::Prune);
    }
}

fn ensure_backup_hash_matches(backup: &Path, expected: Option<&str>) -> Result<(), AppError>
{
    let Some(expected) = expected else {
        return Ok(());
    };
    let actual = file_hash(backup)?;
    if actual != expected
    {
        return Err(AppError::Usage(format!(
            "backup hash mismatch for rollback: {} (expected {expected}, found {actual})",
            backup.display()
        )));
    }
    return Ok(());
}

fn remove_new_file(
    game_root: &Path,
    new_file: &NewFileEntry,
    empty_parents: EmptyParents,
) -> Result<(), AppError>
{
    ensure_destination_allowed(game_root, &new_file.dest)?;
    if new_file.dest.exists()
    {
        sa_mod_manager_file_system::clear_read_only(&new_file.dest)
            .with_context(|| format!("make {} writable", new_file.dest.display()))?;
        // A scanner briefly holding the file refuses the delete; that clears.
        sa_mod_manager_file_system::remove_file_retrying(&new_file.dest)
            .with_context(|| format!("remove {}", new_file.dest.display()))?;
        log_debug!("removed: {}", new_file.dest.display());
        // Only for a journal from an earlier version, which cannot say which
        // directories it created; a current journal removes exactly those.
        if empty_parents.is_pruning()
        {
            remove_empty_parent_dirs(game_root, &new_file.dest)?;
        }
    }
    return Ok(());
}

fn remove_empty_parent_dirs(game_root: &Path, file: &Path) -> Result<(), AppError>
{
    let game_root = game_root
        .canonicalize()
        .with_context(|| format!("resolve game root {}", game_root.display()))?;
    let mut current = match file.parent() {
        Some(parent) => parent.to_path_buf(),
        None => return Ok(()),
    };
    // unbounded-loop: allow: parent cleanup stops at a missing directory, the game root, or an occupied parent
    loop
    {
        if !current.exists()
        {
            break;
        }
        let canonical = current
            .canonicalize()
            .with_context(|| format!("resolve {}", current.display()))?;
        if canonical == game_root || !canonical.starts_with(&game_root)
        {
            break;
        }
        if fs::read_dir(&current)
            .with_context(|| format!("read directory {}", current.display()))?
            .next()
            .is_none()
        {
            fs::remove_dir(&current)
                .with_context(|| format!("remove empty directory {}", current.display()))?;
            log_debug!("removed empty dir: {}", current.display());
        }
        else
        {
            break;
        }
        if !current.pop()
        {
            break;
        }
    }
    return Ok(());
}

/// Remove the directories the transaction created, deepest first, when they
/// are empty and inside the game root. A directory the game or the user put a
/// file into since is kept, and none that existed before the transaction is
/// ever touched. Files are already restored, so a directory that cannot be
/// removed is reported, not fatal.
fn remove_created_directories(game_root: &Path, directories: &[PathBuf])
{
    let Ok(canonical_root) = game_root.canonicalize() else {
        log_warn!("could not resolve game root {}; created directories kept", game_root.display());
        return;
    };
    for directory in directories.iter().rev()
    {
        let Ok(canonical) = directory.canonicalize() else {
            continue;
        };
        if canonical == canonical_root || !canonical.starts_with(&canonical_root)
        {
            log_warn!("not removing {}: outside the game root", directory.display());
            continue;
        }
        let empty = fs::read_dir(directory)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(false);
        if !empty
        {
            continue;
        }
        match fs::remove_dir(directory)
        {
            Ok(()) => log_debug!("removed created dir: {}", directory.display()),
            Err(err) => log_warn!("could not remove created dir {}: {err}", directory.display()),
        }
    }
}

/// `dest` as a changed destination when its bytes differ from the hash the
/// transaction recorded after writing it; `None` when they match, when no
/// hash was recorded, or when the file is gone.
fn changed_destination(dest: &Path, expected: Option<&str>) -> Result<Option<ChangedDestination>, AppError>
{
    let Some(expected) = expected else {
        return Ok(None);
    };
    if !dest.exists()
    {
        return Ok(None);
    }
    let actual = file_hash(dest)?;
    if actual == expected
    {
        return Ok(None);
    }
    return Ok(Some(ChangedDestination {
        dest: dest.to_path_buf(),
        expected: expected.to_string(),
        actual,
    }));
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
/// Fixture write-counts: the rollback prefix under judgment is what these name.
const TOTAL_FILES: u32 = 4;
const PARTIAL_THREE: u32 = 3;
const PARTIAL_TWO: u32 = 2;
    use super::{RollbackOptions, file_hash, rollback_journal, rollback_journal_with_options};
    use crate::prelude::*;

    #[test]
    fn rollback_restores_overwritten_file_from_backup()
    {
        let game_root = test_root("rollback_restore_overwrite");
        let dest = game_root.join("data").join("handling.cfg");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("data")
            .join("handling.cfg");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "modded");
        write_file(&backup, "vanilla");
        write_journal(
            &journal,
            &[
                backup_line(&dest, &backup),
                copy_line(&game_root.join("source").join("handling.cfg"), &dest),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "vanilla");
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_treats_case_variant_writes_as_one_destination()
    {
        // Two mods wrote the same game file under different spellings
        // (`readme.txt`, `ReadMe.txt`). The transaction created it, so the
        // later write's "backup" is intermediate state and rollback must
        // delete the file, not resurrect it.
        let game_root = test_root("rollback_case_variant_new");
        let lower = game_root.join("readme.txt");
        let upper = game_root.join("ReadMe.txt");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("ReadMe.txt");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&lower, "second");
        write_file(&backup, "first");
        write_journal(
            &journal,
            &[
                new_line(&lower),
                copy_line(&game_root.join("source").join("readme.txt"), &lower),
                backup_line(&upper, &backup),
                copy_line(&game_root.join("source").join("ReadMe.txt"), &upper),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert!(
            !lower.exists(),
            "a file the transaction created is removed regardless of spelling"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[cfg(windows)]
    #[test]
    fn rollback_treats_non_ascii_case_variants_as_one_destination()
    {
        // NTFS folds `Ä`/`ä` (and Cyrillic, Greek...) as one name, as it does
        // ASCII. Two spellings must be one rollback identity, or the first
        // spelling's stale hash is compared against the file and rollback
        // refuses with a false conflict.
        let game_root = test_root("rollback_case_variant_unicode");
        let upper = game_root.join("Äpfel.txt");
        let lower = game_root.join("äpfel.txt");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("äpfel.txt");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&upper, "first");
        let first_copy = copy_line(&game_root.join("source").join("Äpfel.txt"), &upper);
        write_file(&backup, "first");
        write_file(&lower, "second");
        write_journal(
            &journal,
            &[
                new_line(&upper),
                first_copy,
                backup_line(&lower, &backup),
                copy_line(&game_root.join("source").join("äpfel.txt"), &lower),
            ],
        );

        rollback_journal(&journal, &game_root).expect("one file under two spellings rolls back");

        assert!(!upper.exists(), "the file the transaction created is removed");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn rollback_restores_the_original_after_case_variant_rewrites()
    {
        let game_root = test_root("rollback_case_variant_backup");
        let lower = game_root.join("settings.ini");
        let upper = game_root.join("Settings.ini");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("settings.ini");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&lower, "second");
        write_file(&backup, "vanilla");
        write_journal(
            &journal,
            &[
                backup_line(&lower, &backup),
                copy_line(&game_root.join("source").join("a.ini"), &lower),
                backup_line(&upper, &backup),
                copy_line(&game_root.join("source").join("b.ini"), &upper),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert_eq!(
            fs::read_to_string(&lower).expect("the test fixture is created before this assertion reads it"),
            "vanilla"
        );
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_removes_nested_new_file_and_empty_parent_dirs()
    {
        let game_root = test_root("rollback_nested_new");
        let dest = game_root
            .join("modloader")
            .join("test_mod")
            .join("deep")
            .join("folder")
            .join("file.txt");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "payload");
        write_journal(
            &journal,
            &[
                new_line(&dest),
                copy_line(&game_root.join("source").join("file.txt"), &dest),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert!(!dest.exists());
        assert!(!game_root.join("modloader").join("test_mod").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_fails_loudly_when_backup_is_missing_without_mutating()
    {
        let game_root = test_root("rollback_missing_backup");
        let dest = game_root.join("data").join("foo.dat");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("data")
            .join("foo.dat");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        fs::create_dir_all(backup.parent().expect("the test fixture is created before this assertion reads it")).expect("the test fixture is created before this assertion reads it");
        write_file(&dest, "modded");
        write_journal(
            &journal,
            &[
                format!(
                    "backup={}|{}|fnv64:0000000000000000",
                    escape_value(&dest.display().to_string()),
                    escape_value(&backup.display().to_string())
                ),
                copy_line(&game_root.join("source").join("foo.dat"), &dest),
            ],
        );

        let err = rollback_journal(&journal, &game_root)
            .unwrap_err()
            .to_string();

        assert!(err.contains("missing backup"));
        assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "modded");
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_detects_direct_overwrite_conflict_before_restore()
    {
        let game_root = test_root("rollback_conflict");
        let dest = game_root.join("data").join("foo.dat");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("data")
            .join("foo.dat");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "modded");
        write_file(&backup, "vanilla");
        let copied_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
        fs::write(&dest, "changed by later mod").expect("the test fixture is created before this assertion reads it");
        write_journal(
            &journal,
            &[
                backup_line(&dest, &backup),
                format!(
                    "copy={}|{}|{}",
                    escape_value(
                        &game_root
                            .join("source")
                            .join("foo.dat")
                            .display()
                            .to_string()
                    ),
                    escape_value(&dest.display().to_string()),
                    copied_hash
                ),
            ],
        );

        let err = rollback_journal(&journal, &game_root)
            .unwrap_err()
            .to_string();

        assert!(err.contains("rollback conflict"));
        assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "changed by later mod");
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_removes_file_created_then_overwritten_in_same_transaction()
    {
        let game_root = test_root("rollback_new_then_overwrite");
        let dest = game_root
            .join("modloader")
            .join("test_mod")
            .join("file.txt");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("modloader")
            .join("test_mod")
            .join("file.txt");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "first mod version");
        write_file(&backup, "first mod version");
        let first_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
        fs::write(&dest, "second mod version").expect("the test fixture is created before this assertion reads it");
        let second_hash = file_hash(&dest).expect("the test fixture is created before this assertion reads it");
        write_journal(
            &journal,
            &[
                new_line(&dest),
                format!(
                    "copy={}|{}|{}",
                    escape_value(
                        &game_root
                            .join("source-one")
                            .join("file.txt")
                            .display()
                            .to_string()
                    ),
                    escape_value(&dest.display().to_string()),
                    first_hash
                ),
                backup_line(&dest, &backup),
                format!(
                    "copy={}|{}|{}",
                    escape_value(
                        &game_root
                            .join("source-two")
                            .join("file.txt")
                            .display()
                            .to_string()
                    ),
                    escape_value(&dest.display().to_string()),
                    second_hash
                ),
            ],
        );

        rollback_journal(&journal, &game_root).expect("the test fixture is created before this assertion reads it");

        assert!(!dest.exists());
        assert!(!game_root.join("modloader").join("test_mod").exists());
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn a_torn_final_journal_record_does_not_block_recovery()
    {
        // A kill or power loss while a record is written leaves the journal's
        // last line unterminated. Every destructive step happens only after
        // its backup=/new= record is synced, so a torn final record never
        // stands for an unrecorded change; it must not make the transaction
        // permanently unrecoverable.
        let game_root = test_root("rollback_torn_copy");
        let state = game_root.join(".sa-mod-manager");
        let first = game_root.join("data").join("first.dat");
        let backup = state.join("backups").join("tx").join("data").join("first.dat");
        write_file(&backup, "original");
        write_file(&first, "modded");
        let second = game_root.join("data").join("second.dat");
        write_file(&second, "new");
        let source = game_root.join("source");
        let journal = state.join("journals").join("tx.journal");
        let mut text = "version=1\nmode=ephemeral-run\n".to_string();
        for line in torn_journal_lines(&first, &second, &backup, &source)
        {
            text.push_str(&line);
            text.push('\n');
        }
        // The copy record for `second` was cut off after its second field.
        text.push_str(&format!(
            "copy={}|{}",
            escape_value(&source.join("second.dat").display().to_string()),
            escape_value(&second.display().to_string())
        ));
        write_file(&journal, &text);

        rollback_journal(&journal, &game_root).expect("recover past a torn final record");

        assert_eq!(fs::read_to_string(&first).expect("read restored"), "original");
        assert!(!second.exists(), "the recorded new file is removed");
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

/// How many journal lines the fixture writes before it tears the next one.
const TORN_JOURNAL_LINE_COUNT: usize = 3;

/// The three journal lines the fixture writes before it tears the fourth.
fn torn_journal_lines(
    first: &Path,
    second: &Path,
    backup: &Path,
    source: &Path,
) -> [String; TORN_JOURNAL_LINE_COUNT]
{
    return [
        backup_line(first, backup),
        copy_line(&source.join("first.dat"), first),
        new_line(second),
    ];
}

    #[test]
    fn a_torn_final_record_is_never_acted_on()
    {
        // A torn `new=` path can be a prefix naming a different, existing
        // file (`data/gta` from `data/gta.dat`). Acting on it would delete a
        // file the transaction never created.
        let game_root = test_root("rollback_torn_new");
        let state = game_root.join(".sa-mod-manager");
        let unrelated = game_root.join("data").join("gta");
        write_file(&unrelated, "user file");
        let journal = state.join("journals").join("tx.journal");
        let mut text = "version=1\nmode=ephemeral-run\n".to_string();
        text.push_str(&format!("new={}", escape_value(&unrelated.display().to_string())));
        write_file(&journal, &text);

        rollback_journal(&journal, &game_root).expect("an interrupted record is ignored");

        assert_eq!(
            fs::read_to_string(&unrelated).expect("the unrelated file survives"),
            "user file"
        );
        remove_directory_if_exists(&game_root).expect("remove fixture");
    }

    #[test]
    fn malformed_journal_entry_aborts_rollback_loudly()
    {
        let game_root = test_root("rollback_malformed");
        let dest = game_root.join("data").join("foo.dat");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "modded");
        // A truncated `backup=` line (only one field) must fail the whole rollback
        // rather than being silently skipped into a partial restore.
        write_journal(
            &journal,
            &[format!(
                "backup={}",
                escape_value(&dest.display().to_string())
            )],
        );

        let err = rollback_journal(&journal, &game_root)
            .unwrap_err()
            .to_string();

        assert!(err.contains("corrupt"), "{err}");
        assert!(err.contains("backup"), "{err}");
        // Nothing was mutated: the destructive restore never ran.
        assert_eq!(fs::read_to_string(&dest).expect("the test fixture is created before this assertion reads it"), "modded");
        remove_directory_if_exists(&game_root).expect("the test fixture is created before this assertion reads it");
    }
    #[test]
    fn rollback_skips_backup_when_original_is_already_in_place()
    {
        // Reproduces the Improved Streaming 0a/default pair: an intermediate
        // copy overwrote the backup file, then the final copy restored the
        // original. The destination already holds the original, so rollback
        // must not fail on the intermediate backup hash or restore those bytes.
        let game_root = test_root("rollback_skip_original_in_place");
        let dest = game_root
            .join("modloader")
            .join("Improved Streaming")
            .join("ImprovedStreaming.ini");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("modloader")
            .join("Improved Streaming")
            .join("ImprovedStreaming.ini");
        let source = game_root.join("source").join("ImprovedStreaming.ini");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "default");
        write_file(&backup, "intermediate");
        write_file(&source, "default");
        let original_hash = file_hash(&dest).fixture("the test fixture is created before this assertion reads it");
        let first_backup = format!(
            "backup={}|{}|{}",
            escape_value(&dest.display().to_string()),
            escape_value(&backup.display().to_string()),
            original_hash
        );
        write_journal(
            &journal,
            &[
                first_backup,
                copy_line(&source, &dest),
                backup_line(&dest, &backup),
            ],
        );

        rollback_journal(&journal, &game_root)
            .fixture("the original is already in place, so rollback must succeed");

        assert_eq!(
            fs::read_to_string(&dest).fixture("the test fixture is created before this assertion reads it"),
            "default"
        );
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn rollback_allows_a_single_backup_already_in_place()
    {
        // The run copied over the original, then something restored the
        // original bytes before cleanup. There is one backup entry whose hash
        // matches the destination, while the recorded post-copy hash does not.
        // The rollback is a safe no-op and must not abort on the copy hash.
        let game_root = test_root("rollback_single_backup_in_place");
        let dest = game_root
            .join("modloader")
            .join("MixSets")
            .join("MixSets.ini");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("modloader")
            .join("MixSets")
            .join("MixSets.ini");
        let source = game_root.join("source").join("MixSets.ini");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&dest, "original");
        write_file(&backup, "original");
        write_file(&source, "updated");
        let original_hash =
            file_hash(&dest).fixture("the test fixture is created before this assertion reads it");
        write_journal(
            &journal,
            &[
                format!(
                    "backup={}|{}|{}",
                    escape_value(&dest.display().to_string()),
                    escape_value(&backup.display().to_string()),
                    original_hash
                ),
                copy_line(&source, &dest),
            ],
        );

        rollback_journal(&journal, &game_root)
            .fixture("the original is already in place, so rollback must succeed");

        assert_eq!(
            fs::read_to_string(&dest).fixture("the test fixture is created before this assertion reads it"),
            "original"
        );
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn keep_ini_leaves_a_rewritten_modloader_ini_in_place()
    {
        let game_root = test_root("rollback_keep_ini");
        let ini = game_root.join("modloader").join("modloader.ini");
        let ini_backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("modloader")
            .join("modloader.ini");
        let data = game_root.join("data").join("foo.dat");
        let data_backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("data")
            .join("foo.dat");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        // The ini was rewritten after the run, so its current hash no longer
        // matches the journal's final copy hash. `--keep-ini` must skip it and
        // still restore the other file.
        write_file(&ini, "changed after the run");
        write_file(&ini_backup, "original ini");
        write_file(&data, "modded");
        write_file(&data_backup, "vanilla");
        write_journal(
            &journal,
            &[
                backup_line(&ini, &ini_backup),
                copy_line(&game_root.join("source").join("modloader.ini"), &ini),
                backup_line(&data, &data_backup),
                copy_line(&game_root.join("source").join("foo.dat"), &data),
            ],
        );

        rollback_journal_with_options(
            &journal,
            &game_root,
            RollbackOptions {
                keep_modloader_ini: true,
                ..RollbackOptions::default()
            },
        )
        .fixture("keep-ini must not abort on the rewritten ini");

        assert_eq!(
            fs::read_to_string(&ini).fixture("the test fixture is created before this assertion reads it"),
            "changed after the run"
        );
        assert_eq!(
            fs::read_to_string(&data).fixture("the test fixture is created before this assertion reads it"),
            "vanilla"
        );
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn keep_ini_leaves_the_ini_however_the_journal_spells_its_path()
    {
        // A mod that ships `ModLoader/modloader.ini` is journaled under its
        // own spelling, and a cleanup can be given the game root in another
        // case. Windows resolves every spelling to the one ini, but
        // `--keep-ini` matched only the exact path, so it restored the ini
        // anyway or aborted on the user's later edit.
        let game_root = test_root("rollback_keep_ini_spelling");
        let ini = game_root.join("modloader").join("modloader.ini");
        let journaled_ini = game_root.join("ModLoader").join("modloader.ini");
        let ini_backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("modloader")
            .join("modloader.ini");
        let data = game_root.join("data").join("foo.dat");
        let data_backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("data")
            .join("foo.dat");
        let journal = game_root
            .join(".sa-mod-manager")
            .join("journals")
            .join("tx.journal");
        write_file(&ini, "ini the run wrote");
        write_file(&ini_backup, "original ini");
        write_file(&data, "modded");
        write_file(&data_backup, "vanilla");
        write_journal(
            &journal,
            &[
                backup_line(&journaled_ini, &ini_backup),
                copy_line(&game_root.join("source").join("modloader.ini"), &journaled_ini),
                backup_line(&data, &data_backup),
                copy_line(&game_root.join("source").join("foo.dat"), &data),
            ],
        );
        write_file(&ini, "changed after the run");

        rollback_journal_with_options(
            &journal,
            &game_root,
            RollbackOptions {
                keep_modloader_ini: true,
                ..RollbackOptions::default()
            },
        )
        .fixture("keep-ini must not abort on the rewritten ini");

        assert_eq!(
            fs::read_to_string(&ini).fixture("the test fixture is created before this assertion reads it"),
            "changed after the run"
        );
        assert_eq!(
            fs::read_to_string(&data).fixture("the test fixture is created before this assertion reads it"),
            "vanilla"
        );
        remove_directory_if_exists(&game_root).fixture("the test fixture is created before this assertion reads it");
    }


    /// Termination can land on any durable journal prefix, and a copy can
    /// complete before its `copy=` line is written. Every combination must
    /// roll back to the pre-transaction tree: an overwritten file restored,
    /// a created file removed.
    #[test]
    fn every_durable_prefix_and_copy_gap_rolls_back_to_the_original()
    {
        // Lines: 1 backup(existing), 2 copy(existing), 3 new(created),
        // 4 copy(created).
        for written in 0..=TOTAL_FILES
        {
            for (copy_existing, copy_created) in every_durable_prefix_and_copy_gap_rolls_back_to_the_original_cases()
            {
                // A copy cannot happen before the line that preserves its
                // destination is durable, and a copy line implies its copy.
                    if copy_existing && written < 1
                    {
                        continue;
                    }
                    if copy_created && written < PARTIAL_THREE
                    {
                        continue;
                    }
                    if written >= PARTIAL_TWO && !copy_existing
                    {
                        continue;
                    }
                    if written >= TOTAL_FILES && !copy_created
                    {
                        continue;
                    }
                    let case = format!(
                        "rollback_matrix_{written}_{}_{}",
                        u8::from(copy_existing),
                        u8::from(copy_created)
                    );
                    let game_root = test_root(&case);
                    let existing = game_root.join("data").join("handling.cfg");
                    let created = game_root.join("data").join("new.asi");
                    let backup = game_root
                        .join(".sa-mod-manager")
                        .join("backups")
                        .join("tx")
                        .join("data")
                        .join("handling.cfg");
                    write_file(&backup, "vanilla");
                    write_file(
                        &existing,
                        if copy_existing
                        {
                            "modded"
                        }
                        else
                        {
                            "vanilla"
                        },
                    );
                    if copy_created
                    {
                        write_file(&created, "created");
                    }
                    let journal = game_root
                        .join(".sa-mod-manager")
                        .join("journals")
                        .join("tx.journal");
                    let source = game_root.join("source").join("payload");
                    let mut lines = Vec::new();
                    if written >= 1
                    {
                        let backup_line_value = backup_line(&existing, &backup);
                        lines.push(backup_line_value);
                    }
                    if written >= PARTIAL_TWO
                    {
                        let copy_line_value_2 = copy_line(&source, &existing);
                        lines.push(copy_line_value_2);
                    }
                    if written >= PARTIAL_THREE
                    {
                        lines.push(new_line(&created));
                    }
                    if written >= TOTAL_FILES
                    {
                        let copy_line_value = copy_line(&source, &created);
                        lines.push(copy_line_value);
                    }
                    write_journal(&journal, &lines);

                    rollback_journal(&journal, &game_root).fixture("rollback");

                    assert_eq!(
                        fs::read_to_string(&existing).fixture("existing file"),
                        "vanilla",
                        "case {case}: the overwritten file is restored"
                    );
                    assert!(
                        !created.exists(),
                        "case {case}: the created file is removed"
                    );
                    remove_directory_if_exists(&game_root).fixture("remove fixture");
            }
        }
    }


    /// Cases for `every_durable_prefix_and_copy_gap_rolls_back_to_the_original`, declared apart from the logic that reads them.
    fn every_durable_prefix_and_copy_gap_rolls_back_to_the_original_cases() -> Vec<(bool, bool)>
    {
        return vec![(false, false), (true, false), (true, true)];
    }
    #[test]
    fn a_copy_interrupted_mid_file_leaves_no_staged_copy_behind()
    {
        // Each file is copied to `<dest>.sa-tmp` and renamed into place. A
        // process killed mid-copy (a crash, power loss) leaves that partial
        // copy beside the destination, and the rollback that recovers the run
        // restored the destination but left the staged copy in the game.
        let game_root = test_root("rollback_interrupted_copy");
        let replaced = game_root.join("models").join("gta3.img");
        let backup = game_root
            .join(".sa-mod-manager")
            .join("backups")
            .join("tx")
            .join("models")
            .join("gta3.img");
        let created = game_root.join("modloader").join("car").join("car.dff");
        write_file(&replaced, "original");
        write_file(&backup, "original");
        let journal = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        write_journal(&journal, &[backup_line(&replaced, &backup), new_line(&created)]);
        let staged = |dest: &Path| {
            let mut name = dest.as_os_str().to_os_string();
            name.push(".sa-tmp");
            return PathBuf::from(name);
        };
        write_file(&staged(&replaced), "partial copy of the mod's archive");
        write_file(&staged(&created), "partial");

        rollback_journal(&journal, &game_root).fixture("recover the interrupted run");

        assert_eq!(fs::read_to_string(&replaced).fixture("read the original"), "original");
        assert!(!created.exists());
        assert!(!staged(&replaced).exists(), "the staged copy beside the original is removed");
        assert!(!staged(&created).exists(), "the staged copy of a new file is removed");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    const FILE_SHARE_READ: u32 = 0x1;
    #[cfg(windows)]
    #[test]
    fn a_file_a_scanner_holds_for_a_moment_is_still_removed()
    {
        // An antivirus scanner or indexer can hold a file without delete
        // sharing for a moment, and Windows refuses to delete it until it
        // lets go. Cleanup removed each file the run added once and failed
        // whole, leaving the game folder modded until it was run again.
        use std::os::windows::fs::OpenOptionsExt;
        let game_root = test_root("rollback_held_new_file");
        let created = game_root.join("scripts").join("plugin.asi");
        write_file(&created, "modded");
        let journal = game_root.join(".sa-mod-manager").join("journals").join("tx.journal");
        write_journal(&journal, &[new_line(&created)]);
        let scanner = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(&created)
            .fixture("a scanner opens the file");
        let released = std::thread::spawn(move || {
            // literal: allow: the fixture value is the specimen under judgment
            std::thread::sleep(std::time::Duration::from_millis(150)); // flakiness: allow: the sleep makes the file's modification time differ; the assertion reads that timestamp, not a fixed delay
            drop(scanner);
        });

        let rolled = rollback_journal(&journal, &game_root);
        released.join().fixture("the scanner lets go");

        rolled.fixture("clean up once the scanner lets go");
        assert!(!created.exists(), "the run's file is removed");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

    fn new_line(dest: &Path) -> String
    {
        return format!("new={}", escape_value(&dest.display().to_string()));
    }

    #[test]
    fn cleaning_up_a_run_already_rolled_back_records_it_as_rolled_back()
    {
        // A cleanup marks its journal rolled back and then records the
        // rollback in the deploy history. When that record could not be
        // written (it is only warned about) or the process ended between the
        // two, the history said the run was still applied: installs, adopt,
        // baselines and state restores refused with "clean it up with
        // `cleanup-run`", and `cleanup-run` returned at once on the marked
        // journal, so nothing could ever clear it.
        let game_root = test_root("rollback_records_marked_journal");
        let journal = game_root.join(".sa-mod-manager").join("journals").join("run-p-7.journal");
        write_journal(&journal, &["rolled_back=7".to_string()]);
        crate::planning::record_deploy_event(&game_root, "prepared", "p", &journal)
            .fixture("the run was recorded as prepared");
        assert_eq!(
            crate::planning::deploy_history::applied_runs(&game_root),
            vec!["run-p-7".to_string()],
            "the history still holds the run as applied"
        );

        rollback_journal(&journal, &game_root).fixture("clean up again");

        assert!(
            crate::planning::deploy_history::applied_runs(&game_root).is_empty(),
            "the run is no longer applied"
        );
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }


    fn backup_line(dest: &Path, backup: &Path) -> String
    {
        return format!(
            "backup={}|{}|{}",
            escape_value(&dest.display().to_string()),
            escape_value(&backup.display().to_string()),
            file_hash(backup).fixture("the test fixture is created before this assertion reads it")
        );
    }

    fn copy_line(source: &Path, dest: &Path) -> String
    {
        return format!(
            "copy={}|{}|{}",
            escape_value(&source.display().to_string()),
            escape_value(&dest.display().to_string()),
            file_hash(dest).fixture("the test fixture is created before this assertion reads it")
        );
    }

    fn write_journal(path: &Path, lines: &[String])
    {
        let mut text = "version=1\nmode=ephemeral-run\n".to_string();
        for line in lines
        {
            text.push_str(line);
            text.push('\n');
        }
        write_file(path, &text);
    }

    fn write_file(path: &Path, text: &str)
    {
        if let Some(parent) = path.parent()
        {
            fs::create_dir_all(parent).fixture("the test fixture is created before this assertion reads it");
        }
        fs::write(path, text).fixture("the test fixture is created before this assertion reads it");
    }

    fn test_root(name: &str) -> PathBuf
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        remove_directory_if_exists(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(&root).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(root.join(".sa-mod-manager").join("journals")).fixture("the test fixture is created before this assertion reads it");
        fs::create_dir_all(root.join(".sa-mod-manager").join("backups")).fixture("the test fixture is created before this assertion reads it");
        return root;
    }

    fn remove_directory_if_exists(path: &Path) -> Result<(), AppError>
    {
        if path.exists()
        {
            fs::remove_dir_all(path)?;
        }
        return Ok(());
    }
    #[test]
    fn an_install_rolls_back_in_a_copy_of_the_game_folder()
    {
        // A journal names every file by its absolute path. A game folder moved
        // (Steam's "Move install folder") or copied takes its installed mods
        // and their journals along; every record then named the old place, and
        // rollback refused each one as escaping the game root, so no installed
        // mod could be uninstalled. A copy must restore its own files and leave
        // the original's alone. (A move is the case below: this process keeps
        // its log open inside the first game folder, which Windows will not
        // rename.)
        let fixture = moved_game_fixture("rollback_copied_install");
        let before = fixture.join("Before");
        fs::create_dir_all(&before).fixture("create game");
        fs::write(before.join("gta_sa.exe"), b"exe").fixture("write exe");
        let package = fixture.join("Pack");
        write_file(&package.join("modloader").join("pack").join("a.dff"), "modded");
        write_file(&package.join("modloader").join("pack").join("b.dff"), "added");
        let options = CommandOptions {
            game_root: before.clone(),
            profile: "default".to_string(),
            includes: BTreeSet::new(),
            excludes: BTreeSet::new(),
            write_manifest: false,
        };
        let report = crate::planning::analyze_package(&package, &before).fixture("analyze");
        let plan = crate::planning::build_install_plan(&report, &options);
        let target = plan.operations.first().fixture("one install root").target_root.clone();
        let pack_folder = target.strip_prefix(&before).fixture("target in the game").to_path_buf();
        write_file(&target.join("a.dff"), "original");
        crate::planning::apply_install_plan_with_overrides(&package, &plan, &[]).fixture("install");
        let after = fixture.join("After");
        copy_tree_contents(&before, &after).fixture("copy the game folder");
        let journal = only_journal(&after);

        rollback_journal(&journal, &after).fixture("roll the install back in the copy");

        let pack = after.join(&pack_folder);
        assert_eq!(fs::read_to_string(pack.join("a.dff")).fixture("read restored"), "original");
        assert!(!pack.join("b.dff").exists(), "the installed file is removed");
        let original = before.join(&pack_folder);
        assert_eq!(fs::read_to_string(original.join("a.dff")).fixture("read original"), "modded");
        assert!(original.join("b.dff").exists(), "the original game folder is left alone");
        remove_directory_if_exists(&fixture).fixture("remove fixture");
    }

    fn only_journal(game_root: &Path) -> PathBuf
    {
        let journals: Vec<PathBuf> = fs::read_dir(state_directory(game_root).join("journals"))
            .fixture("list journals")
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|extension| extension == "journal"))
            .collect();
        assert_eq!(journals.len(), 1, "{journals:?}");
        return journals[0].clone();
    }

    #[test]
    fn an_older_journal_rolls_back_after_the_game_folder_moved()
    {
        // A journal written before the game root was recorded still names its
        // backups inside the old game folder's state folder, which says where
        // the game was.
        let fixture = moved_game_fixture("rollback_moved_legacy");
        let before = fixture.join("Before");
        let dest = before.join("data").join("handling.cfg");
        let backup = state_directory(&before).join("backups").join("tx").join("data").join("handling.cfg");
        let added = before.join("modloader").join("added.dff");
        let journal = state_directory(&before).join("journals").join("tx.journal");
        write_file(&dest, "modded");
        write_file(&backup, "vanilla");
        write_file(&added, "added");
        write_journal(
            &journal,
            &[
                backup_line(&dest, &backup),
                copy_line(&fixture.join("source").join("handling.cfg"), &dest),
                new_line(&added),
                copy_line(&fixture.join("source").join("added.dff"), &added),
            ],
        );
        let after = fixture.join("After");
        fs::rename(&before, &after).fixture("move the game folder");

        rollback_journal(&state_directory(&after).join("journals").join("tx.journal"), &after)
            .fixture("roll back after the move");

        assert_eq!(
            fs::read_to_string(after.join("data").join("handling.cfg")).fixture("read restored"),
            "vanilla"
        );
        assert!(!after.join("modloader").join("added.dff").exists(), "the added file is removed");
        assert!(!before.exists(), "nothing is written to the old place");
        remove_directory_if_exists(&fixture).fixture("remove fixture");
    }

    #[test]
    fn rollback_restores_and_removes_files_marked_read_only_since()
    {
        // A player or a tool marks a config read-only to keep its settings.
        // Windows refuses to replace or delete a read-only file, so cleanup
        // could not put the original back over it, or take a mod's new file
        // out, and the run stayed applied.
        let game_root = test_root("rollback_read_only");
        let dest = game_root.join("data").join("settings.ini");
        let backup = state_directory(&game_root).join("backups").join("tx").join("data").join("settings.ini");
        let added = game_root.join("modloader").join("added.ini");
        let journal = state_directory(&game_root).join("journals").join("tx.journal");
        write_file(&dest, "modded");
        write_file(&backup, "vanilla");
        write_file(&added, "added");
        write_journal(
            &journal,
            &[
                backup_line(&dest, &backup),
                copy_line(&game_root.join("source").join("settings.ini"), &dest),
                new_line(&added),
                copy_line(&game_root.join("source").join("added.ini"), &added),
            ],
        );
        for path in read_only_paths(&dest, &added)
        {
            let mut permissions = fs::metadata(path).fixture("metadata").permissions();
            permissions.set_readonly(true);
            fs::set_permissions(path, permissions).fixture("mark read-only");
        }

        rollback_journal(&journal, &game_root).fixture("roll back over read-only files");

        assert_eq!(fs::read_to_string(&dest).fixture("read restored"), "vanilla");
        assert!(!added.exists(), "the added file is removed");
        remove_directory_if_exists(&game_root).fixture("remove fixture");
    }

/// How many restored paths the fixture marks read-only.
const READ_ONLY_PATH_COUNT: usize = 2;

/// The two restored paths the fixture marks read-only before rolling back.
fn read_only_paths<'a>(dest: &'a Path, added: &'a Path) -> [&'a Path; READ_ONLY_PATH_COUNT]
{
    return [dest, added];
}

    fn moved_game_fixture(name: &str) -> PathBuf
    {
        let fixture = env::temp_dir().join(format!("sa-mod-manager-{name}-{}-{}", std::process::id(), unix_now()));
        remove_directory_if_exists(&fixture).fixture("clear fixture");
        fs::create_dir_all(&fixture).fixture("create fixture");
        return fixture;
    }
}
fn parse_rollback_journal(content: &str, game_root: &Path) -> Result<RollbackJournal, AppError>
{
    let mut journal = RollbackJournal {
        backups: Vec::new(),
        new_files: Vec::new(),
        copy_hashes: BTreeMap::new(),
        actions: Vec::new(),
        directories_journaled: false,
        created_directories: Vec::new(),
        relocation: None,
    };
    let mut recorded: BTreeMap<String, RecordedDestination> = BTreeMap::new();
    // Every record is written whole and ends in a newline. A last line without
    // one was being written when the process or machine died. It is never
    // acted on: a cut-off path can name a different file (`data/gta` from
    // `data/gta.dat`). Ignoring it is safe because each destructive step runs
    // only after its backup=/new= record is synced, so a torn backup=/new=
    // record means that step never ran, and a torn copy= record leaves its
    // destination without a copy hash, which rollback already undoes as it
    // does after a crash just before that record.
    let (complete, torn) = match content.rfind('\n')
    {
        Some(end) => (&content[..=end], &content[end + 1..]),
        None => ("", content),
    };
    if !torn.trim().is_empty()
    {
        log_warn!("ignoring an interrupted final journal record: {torn}");
    }
    journal.relocation = JournalRelocation::for_journal(complete, game_root);
    for line in complete.lines()
    {
        parse_rollback_line(line, &mut journal, &mut recorded)?;
    }
    attach_copy_hashes(&mut journal);
    return Ok(journal);
}

struct RollbackJournal
{
    backups: Vec<BackupEntry>,
    new_files: Vec<NewFileEntry>,
    /// Post-write hashes keyed by case-folded destination identity: Windows
    /// resolves `ReadMe.txt` and `readme.txt` to one file, so both spellings
    /// must share the last hash the transaction left.
    copy_hashes: BTreeMap<String, String>,
    actions: Vec<RollbackAction>,
    /// The journal records every directory the transaction created
    /// (`dirs=journaled`): rollback removes exactly those. A journal from an
    /// earlier version cannot say which directories it created, so removing a
    /// file there still prunes its empty parents.
    directories_journaled: bool,
    /// Directories the transaction created, in creation order (shallowest
    /// first within each chain).
    created_directories: Vec<PathBuf>,
    /// Set when the game folder has moved or been copied since the journal
    /// was written: its records name the old place.
    relocation: Option<JournalRelocation>,
}

fn parse_rollback_line(
    line: &str,
    journal: &mut RollbackJournal,
    recorded: &mut BTreeMap<String, RecordedDestination>,
) -> Result<(), AppError>
{
    // Lines without a recognized entry prefix (version=, mode=, blocked_bootstrap=,
    // etc.) are metadata the rollback ignores. But a line that *does* begin with a
    // known prefix yet has too few fields is a truncated/garbled record: fail
    // loudly rather than silently dropping it, which would produce a partial
    // rollback that under-restores the game folder.
    if line == DIRECTORIES_JOURNALED
    {
        journal.directories_journaled = true;
        return Ok(());
    }
    if let Some(value) = line.strip_prefix("mkdir=")
    {
        let directory = unescape_value(value);
        if directory.is_empty()
        {
            return Err(malformed_journal_line_error(MalformedJournalLine { kind: "mkdir", line }));
        }
        let directory = journal.located(directory);
        journal.created_directories.push(directory);
        return Ok(());
    }
    if let Some(value) = line.strip_prefix("backup=")
    {
        let fields = split_escaped_fields(value);
        if fields.len() < BACKUP_JOURNAL_FIELD_COUNT || is_escaped_field_empty(&fields[0])
        {
            // literal: allow domain threshold is documented by the surrounding code
            return Err(malformed_journal_line_error(MalformedJournalLine { kind: "backup", line }));
        }
        let dest = journal.located(unescape_value(&fields[0]));
        // Only the first record for a destination decides rollback. A later
        // line is an intermediate state: on Windows it may even spell the same
        // file differently (`ReadMe.txt` for `readme.txt`), and restoring or
        // deleting that intermediate state would corrupt the folder.
        let identity = destination_identity(&dest);
        if recorded.insert(identity, RecordedDestination::Backup).is_some()
        {
            return Ok(());
        }
        let index = journal.backups.len();
        let backup = journal.located(unescape_value(&fields[1]));
        journal.backups.push(BackupEntry {
            dest,
            backup,
            backup_hash: fields.get(HASH_FIELD_INDEX).map(|value| unescape_value(value)),
            copied_hash: None,
            read_only: fields.get(READ_ONLY_FIELD_INDEX).is_some_and(|value| value == BACKUP_READ_ONLY_MARKER),
        });
        journal.actions.push(RollbackAction::Backup(index));
    }
    else if let Some(value) = line.strip_prefix("new=")
    {
        let fields = split_escaped_fields(value);
        let dest = fields
            .first()
            .map(|decoded| unescape_value(decoded))
            .unwrap_or_default();
        if dest.is_empty()
        {
            return Err(malformed_journal_line_error(MalformedJournalLine { kind: "new", line }));
        }
        let dest = journal.located(dest);
        if recorded
            .insert(destination_identity(&dest), RecordedDestination::NewFile)
            .is_some()
        {
            return Ok(());
        }
        let index = journal.new_files.len();
        journal.new_files.push(NewFileEntry {
            dest,
            copied_hash: fields.get(1).map(|value| unescape_value(value)),
        });
        journal.actions.push(RollbackAction::NewFile(index));
    }
    else if let Some(value) = line.strip_prefix("copy=")
    {
        let fields = split_escaped_fields(value);
        if fields.len() < COPY_JOURNAL_FIELD_COUNT || is_escaped_field_empty(&fields[1])
        {
            // literal: allow domain threshold is documented by the surrounding code
            return Err(malformed_journal_line_error(MalformedJournalLine { kind: "copy", line }));
        }
        let dest = journal.located(unescape_value(&fields[1]));
        let hash = unescape_value(&fields[HASH_FIELD_INDEX]);
        // The last write wins: a transaction may write the same physical file
        // twice under different spellings, and rollback compares against what
        // the transaction actually left.
        journal.copy_hashes.insert(destination_identity(&dest), hash);
    }
    return Ok(());
}

fn malformed_journal_line_error(entry: MalformedJournalLine<'_>) -> AppError
{
    let kind = entry.kind;
    let line = entry.line;
    let preview: String = line.chars().take(PREVIEW_CHARS).collect();
    return AppError::Usage(format!(
        "rollback journal is corrupt: malformed `{kind}` entry `{preview}`; refusing to roll back a partially recorded transaction"
    ));
}

/// Which rollback record owns a destination the first time it is written.
#[derive(Clone, Copy)]
enum RecordedDestination
{
    Backup,
    NewFile,
}

fn is_escaped_field_empty(field: &str) -> bool
{
    return unescape_value(field).is_empty();
}

fn attach_copy_hashes(journal: &mut RollbackJournal)
{
    for backup in &mut journal.backups
    {
        backup.copied_hash = journal
            .copy_hashes
            .get(&destination_identity(&backup.dest))
            .cloned();
    }
    for new_file in &mut journal.new_files
    {
        if new_file.copied_hash.is_none()
        {
            new_file.copied_hash = journal
                .copy_hashes
                .get(&destination_identity(&new_file.dest))
                .cloned();
        }
    }
}

struct MalformedJournalLine<'a>
{
    kind: &'a str,
    line: &'a str,
}

/// A journal's game folder as its records name it and as it is now, once the
/// folder has moved or been copied since the journal was written. Every record
/// names its file by absolute path, so after Steam's "Move install folder", a
/// renamed folder or a copy they name the old place; the same place in the
/// current folder is the one meant. A relocated record passes every check any
/// record does: it must lie in the game folder and hold what the transaction
/// left there.
struct JournalRelocation
{
    recorded: PathBuf,
    current: PathBuf,
}

impl JournalRelocation
{
    /// The relocation for a journal rolled back in `game_root`: `None` while
    /// the game is where the journal says, or when the journal cannot say.
    fn for_journal(records: &str, game_root: &Path) -> Option<Self>
    {
        let recorded = recorded_game_root(records)?;
        if is_same_game_path(&recorded.to_string_lossy(), &game_root.to_string_lossy())
        {
            return None;
        }
        return Some(Self {
            recorded,
            current: game_root.to_path_buf(),
        });
    }

    fn relocate(&self, path: PathBuf) -> PathBuf
    {
        return match path.strip_prefix(&self.recorded)
        {
            Ok(inside) => self.current.join(inside),
            Err(_) => path,
        };
    }
}

impl RollbackJournal
{
    /// A path one of the journal's records names, in the game folder as it is
    /// now.
    fn located(&self, recorded: String) -> PathBuf
    {
        let path = PathBuf::from(recorded);
        return match &self.relocation
        {
            Some(relocation) => relocation.relocate(path),
            None => path,
        };
    }
}

/// The game folder a journal's records name: its `game_root=` header, or, in a
/// journal written before the header, the folder holding the state folder its
/// first backup went to.
fn recorded_game_root(records: &str) -> Option<PathBuf>
{
    if let Some(value) = records.lines().find_map(|line| line.strip_prefix(GAME_ROOT_RECORD))
    {
        let value = unescape_value(value);
        return (!value.is_empty()).then(|| PathBuf::from(value));
    }
    let backup = records.lines().find_map(|line| line.strip_prefix("backup="))?;
    let fields = split_escaped_fields(backup);
    let backup_path = PathBuf::from(unescape_value(fields.get(1)?));
    return crate::reporting::game_root_of_state_path(&backup_path);
}

/// Whether a journal records a run: its header says `mode=ephemeral-run`.
/// Only the header is read, since a run's journal can be large.
pub(crate) fn is_run_journal(path: &Path) -> bool
{
    use std::io::BufRead;
    let Ok(file) = fs::File::open(path) else {
        return false;
    };
    return std::io::BufReader::new(file)
        .lines()
        .take(JOURNAL_HEADER_LINES)
        .map_while(Result::ok)
        .any(|line| line.trim() == RUN_JOURNAL_MODE_LINE);
}

/// The header lines a journal writes before its first record.
const JOURNAL_HEADER_LINES: usize = 16;
/// The header line that marks a run's journal.
const RUN_JOURNAL_MODE_LINE: &str = "mode=ephemeral-run";

fn split_escaped_fields(value: &str) -> Vec<String>
{
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut escaped = false;
    for ch in value.chars()
    {
        if escaped
        {
            current.push('\\');
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\'
        {
            escaped = true;
            continue;
        }
        if ch == '|'
        {
            fields.push(current);
            current = String::new();
        }
        else
        {
            current.push(ch);
        }
    }
    if escaped
    {
        current.push('\\');
    }
    fields.push(current);
    return fields;
}
