use crate::prelude::*;

/// A journal line's third field carries the backup hash; previews cap at 120.
const HASH_FIELD_INDEX: usize = 2;
const PREVIEW_CHARS: usize = 120;

use super::copy_journal::{DIRECTORIES_JOURNALED, file_hash, temporary_sibling};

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
    // Checked before the records are parsed: the marker is written last, so
    // even a journal whose final record was torn is already restored.
    if journal_already_rolled_back(&content)
    {
        log_info!("already rolled back, nothing to restore: {}", journal_path.display());
        // The rollback that marked it records itself in the deploy history
        // only afterwards, and a failure there is only warned about. Until it
        // is recorded the history holds the run as applied, and installs,
        // adopt, baselines and state restores refuse, pointing here.
        if super::deploy_history::recorded_as_applied(game_root, journal_path)
            && let Err(err) = crate::planning::record_deploy_event(game_root, "rolled-back", "", journal_path)
        {
            log_warn!("could not record deploy history: {err}");
        }
        return Ok(());
    }
    let rollback = parse_rollback_journal(&content)?;
    let mut skipped = KeptDestinations::default();
    if options.keep_modloader_ini
    {
        skipped.keep(&game_root.join("modloader").join("modloader.ini"));
    }

    let preflight = preflight_new_files(game_root, &rollback.new_files, &skipped)
        .and_then(|()| preflight_backups(game_root, &rollback.backups, &skipped));
    if let Err(err) = preflight
    {
        // A run stacked on this one replaces its files; cleaning that run up
        // first is all a refusal then takes, so say which one it is.
        let later = super::deploy_history::applied_runs_after(game_root, journal_path);
        if later.is_empty()
        {
            return Err(err);
        }
        let (runs, state) = if later.len() == 1
        {
            ("run", "was prepared after this one and is still applied")
        }
        else
        {
            ("runs", "were prepared after this one and are still applied")
        };
        return Err(AppError::Usage(format!(
            "{err}; {runs} {} {state} and may have replaced its files: clean up the later runs first, newest first",
            later.join(", ")
        )));
    }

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

fn journal_already_rolled_back(content: &str) -> bool
{
    return content.lines().any(|line| line.starts_with(ROLLED_BACK_RECORD));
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

    fn contains(&self, dest: &Path) -> bool
    {
        return self.identities.contains(&kept_identity(dest));
    }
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

fn malformed_journal_line_error(entry: MalformedJournalLine<'_>) -> AppError
{
    let kind = entry.kind;
    let line = entry.line;
    let preview: String = line.chars().take(PREVIEW_CHARS).collect();
    return AppError::Usage(format!(
        "rollback journal is corrupt: malformed `{kind}` entry `{preview}`; refusing to roll back a partially recorded transaction"
    ));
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

fn is_escaped_field_empty(field: &str) -> bool
{
    return unescape_value(field).is_empty();
}

struct MalformedJournalLine<'a>
{
    kind: &'a str,
    line: &'a str,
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
