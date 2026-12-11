use crate::prelude::*;

/// A journal line's third field carries the backup hash; previews cap at 120.
const HASH_FIELD_INDEX: usize = 2;
const PREVIEW_CHARS: usize = 120;

use super::copy_journal::{DIRECTORIES_JOURNALED, file_hash};

/// Upper bound on a rollback journal's size. One line per installed file plus a
/// small header; 64 MiB covers installs with millions of files while refusing a
/// pathological/corrupt journal instead of reading it whole into memory.
const MAX_JOURNAL_BYTES: u64 = 64 * 1024 * 1024;
const BACKUP_JOURNAL_FIELD_COUNT: usize = 2;
const COPY_JOURNAL_FIELD_COUNT: usize = 3;

/// Optional rollback behavior. `keep_modloader_ini` leaves the current
/// `modloader/modloader.ini` untouched while restoring everything else; useful
/// when ModLoader or the user rewrote the ini after the run and those edits
/// should survive cleanup.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RollbackOptions
{
    pub(crate) keep_modloader_ini: bool,
}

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
    let rollback = parse_rollback_journal(&content)?;
    let mut skipped = KeptDestinations::default();
    if options.keep_modloader_ini
    {
        skipped.keep(&game_root.join("modloader").join("modloader.ini"));
    }

    preflight_new_files(game_root, &rollback.new_files, &skipped)?;
    preflight_backups(game_root, &rollback.backups, &skipped)?;

    apply_rollback_actions(game_root, &rollback, &skipped)?;
    if rollback.directories_journaled
    {
        remove_created_directories(game_root, &rollback.created_directories);
    }

    log_info!("rollback complete: {}", journal_path.display());
    if let Err(err) = crate::planning::record_deploy_event(game_root, "rolled-back", "", journal_path)
    {
        log_warn!("could not record deploy history: {err}");
    }
    return Ok(());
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

    fn contains(&self, dest: &Path) -> bool
    {
        return self.identities.contains(&kept_identity(dest));
    }
}

fn kept_identity(dest: &Path) -> String
{
    let absolute = std::path::absolute(dest).unwrap_or_else(|_| dest.to_path_buf());
    return destination_identity(&absolute);
}

/// Which rollback record owns a destination the first time it is written.
#[derive(Clone, Copy)]
enum RecordedDestination
{
    Backup,
    NewFile,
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
}

struct NewFileEntry
{
    dest: PathBuf,
    copied_hash: Option<String>,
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

fn parse_rollback_journal(content: &str) -> Result<RollbackJournal, AppError>
{
    let mut journal = RollbackJournal {
        backups: Vec::new(),
        new_files: Vec::new(),
        copy_hashes: BTreeMap::new(),
        actions: Vec::new(),
        directories_journaled: false,
        created_directories: Vec::new(),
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
    for line in complete.lines()
    {
        parse_rollback_line(line, &mut journal, &mut recorded)?;
    }
    attach_copy_hashes(&mut journal);
    return Ok(journal);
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
        journal.created_directories.push(PathBuf::from(directory));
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
        let dest = PathBuf::from(unescape_value(&fields[0]));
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
        journal.backups.push(BackupEntry {
            dest,
            backup: PathBuf::from(unescape_value(&fields[1])),
            backup_hash: fields.get(HASH_FIELD_INDEX).map(|value| unescape_value(value)),
            copied_hash: None,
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
        let dest = PathBuf::from(dest);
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
        let dest = PathBuf::from(unescape_value(&fields[1]));
        let hash = unescape_value(&fields[HASH_FIELD_INDEX]);
        // The last write wins: a transaction may write the same physical file
        // twice under different spellings, and rollback compares against what
        // the transaction actually left.
        journal.copy_hashes.insert(destination_identity(&dest), hash);
    }
    return Ok(());
}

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

struct MalformedJournalLine<'a>
{
    kind: &'a str,
    line: &'a str,
}

fn is_escaped_field_empty(field: &str) -> bool
{
    return unescape_value(field).is_empty();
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

fn preflight_new_files(
    game_root: &Path,
    new_files: &[NewFileEntry],
    skipped: &KeptDestinations,
) -> Result<(), AppError>
{
    for new_file in new_files
    {
        if skipped.contains(&new_file.dest)
        {
            continue;
        }
        ensure_destination_allowed(game_root, &new_file.dest)?;
        ensure_current_hash_matches(&new_file.dest, new_file.copied_hash.as_deref())?;
    }
    return Ok(());
}

fn preflight_backups(
    game_root: &Path,
    backups: &[BackupEntry],
    skipped: &KeptDestinations,
) -> Result<(), AppError>
{
    for backup in backups
    {
        if skipped.contains(&backup.dest)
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
        ensure_current_hash_matches(&backup.dest, backup.copied_hash.as_deref())?;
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
                if skipped.contains(&entry.dest)
                {
                    continue;
                }
                restore_backup_file(game_root, entry)?
            }
            RollbackAction::NewFile(index) => {
                let entry = &rollback.new_files[*index];
                if skipped.contains(&entry.dest)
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

fn restore_backup_file(game_root: &Path, backup: &BackupEntry) -> Result<(), AppError>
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

/// Whether removing a file also prunes the directories left empty.
#[derive(Clone, Copy)]
enum EmptyParents
{
    Prune,
    Keep,
}

impl EmptyParents
{
    fn prunes(self) -> bool
    {
        return matches!(self, EmptyParents::Prune);
    }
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
        fs::remove_file(&new_file.dest)
            .with_context(|| format!("remove {}", new_file.dest.display()))?;
        log_debug!("removed: {}", new_file.dest.display());
        // Only for a journal from an earlier version, which cannot say which
        // directories it created; a current journal removes exactly those.
        if empty_parents.prunes()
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

fn ensure_current_hash_matches(dest: &Path, expected: Option<&str>) -> Result<(), AppError>
{
    let Some(expected) = expected else {
        return Ok(());
    };
    if !dest.exists()
    {
        return Ok(());
    }
    let actual = file_hash(dest)?;
    if actual != expected
    {
        return Err(AppError::Usage(format!(
            "rollback conflict: {} changed after this transaction (expected {expected}, found {actual})",
            dest.display()
        )));
    }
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

#[cfg(test)]
mod tests
{
    include!("part_01_tests_01.rs");
}
