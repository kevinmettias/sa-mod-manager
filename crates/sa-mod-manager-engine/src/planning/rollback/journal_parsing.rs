//! Parses a rollback journal's complete records into the backups, new files and actions a rollback undoes.

use super::super::copy_journal::{BACKUP_READ_ONLY_MARKER, DIRECTORIES_JOURNALED};
use super::{log_warn, PathBuf, Path, AppError, BTreeMap, JournalRelocation, unescape_value, destination_identity};

/// A journal line's third field carries the backup hash; previews cap at 120.
pub(super) const HASH_FIELD_INDEX: usize = 2;

/// Where a `backup=` record marks a read-only original.
pub(super) const READ_ONLY_FIELD_INDEX: usize = 3;

pub(super) const PREVIEW_CHARS: usize = 120;

pub(super) const BACKUP_JOURNAL_FIELD_COUNT: usize = 2;

pub(super) const COPY_JOURNAL_FIELD_COUNT: usize = 3;

pub(super) enum RollbackAction
{
    Backup(usize),
    NewFile(usize),
}

pub(super) struct BackupEntry
{
    pub(super) dest: PathBuf,
    pub(super) backup: PathBuf,
    pub(super) backup_hash: Option<String>,
    /// What the transaction wrote here, in order; empty when nothing recorded it.
    pub(super) copied_hashes: Vec<String>,
    /// The original was read-only; rollback marks it read-only again.
    pub(super) read_only: bool,
}

pub(super) struct NewFileEntry
{
    pub(super) dest: PathBuf,
    /// What the transaction wrote here, in order; empty when nothing recorded it.
    pub(super) copied_hashes: Vec<String>,
}

pub(super) fn parse_rollback_journal(content: &str, game_root: &Path) -> Result<RollbackJournal, AppError>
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
    let torn_start = content.rfind('\n').map_or(0, |end| end.saturating_add(1));
    let (complete, torn) = content.split_at_checked(torn_start).unwrap_or(("", content));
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

pub(super) struct RollbackJournal
{
    pub(super) backups: Vec<BackupEntry>,
    pub(super) new_files: Vec<NewFileEntry>,
    /// Post-write hashes keyed by case-folded destination identity: Windows
    /// resolves `ReadMe.txt` and `readme.txt` to one file, so both spellings
    /// must share the hashes the transaction left. All are kept, not only the
    /// last: an archive edit records its hash before it swaps the archive in, so
    /// a killed transaction can leave the bytes of the write before.
    pub(super) copy_hashes: BTreeMap<String, Vec<String>>,
    pub(super) actions: Vec<RollbackAction>,
    /// The journal records every directory the transaction created
    /// (`dirs=journaled`): rollback removes exactly those. A journal from an
    /// earlier version cannot say which directories it created, so removing a
    /// file there still prunes its empty parents.
    pub(super) directories_journaled: bool,
    /// Directories the transaction created, in creation order (shallowest
    /// first within each chain).
    pub(super) created_directories: Vec<PathBuf>,
    /// Set when the game folder has moved or been copied since the journal
    /// was written: its records name the old place.
    pub(super) relocation: Option<JournalRelocation>,
}

pub(super) fn parse_rollback_line(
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
        let (dest_field, backup_field) = match fields.get(..BACKUP_JOURNAL_FIELD_COUNT)
        {
            Some([dest_field, backup_field]) if !is_escaped_field_empty(dest_field) => (dest_field, backup_field),
            // literal: allow domain threshold is documented by the surrounding code
            _ => return Err(malformed_journal_line_error(MalformedJournalLine { kind: "backup", line })),
        };
        let dest = journal.located(unescape_value(dest_field));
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
        let backup = journal.located(unescape_value(backup_field));
        journal.backups.push(BackupEntry {
            dest,
            backup,
            backup_hash: fields.get(HASH_FIELD_INDEX).map(|value| unescape_value(value)),
            copied_hashes: Vec::new(),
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
            copied_hashes: fields.get(1).map(|value| unescape_value(value)).into_iter().collect(),
        });
        journal.actions.push(RollbackAction::NewFile(index));
    }
    else if let Some(value) = line.strip_prefix("copy=")
    {
        let fields = split_escaped_fields(value);
        let (dest_field, hash_field) = match fields.get(..COPY_JOURNAL_FIELD_COUNT)
        {
            Some([_, dest_field, hash_field]) if !is_escaped_field_empty(dest_field) => (dest_field, hash_field),
            // literal: allow domain threshold is documented by the surrounding code
            _ => return Err(malformed_journal_line_error(MalformedJournalLine { kind: "copy", line })),
        };
        let dest = journal.located(unescape_value(dest_field));
        let hash = unescape_value(hash_field);
        // A transaction may write the same physical file twice under different
        // spellings; rollback compares against everything it wrote there.
        journal.copy_hashes.entry(destination_identity(&dest)).or_default().push(hash);
    }
    return Ok(());
}

pub(super) fn malformed_journal_line_error(entry: MalformedJournalLine<'_>) -> AppError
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
pub(super) enum RecordedDestination
{
    Backup,
    NewFile,
}

pub(super) fn is_escaped_field_empty(field: &str) -> bool
{
    return unescape_value(field).is_empty();
}

pub(super) fn attach_copy_hashes(journal: &mut RollbackJournal)
{
    for backup in &mut journal.backups
    {
        backup.copied_hashes = journal
            .copy_hashes
            .get(&destination_identity(&backup.dest))
            .cloned()
            .unwrap_or_default();
    }
    for new_file in &mut journal.new_files
    {
        if new_file.copied_hashes.is_empty()
        {
            new_file.copied_hashes = journal
                .copy_hashes
                .get(&destination_identity(&new_file.dest))
                .cloned()
                .unwrap_or_default();
        }
    }
}

pub(super) struct MalformedJournalLine<'a>
{
    pub(super) kind: &'a str,
    pub(super) line: &'a str,
}

impl RollbackJournal
{
    /// A path one of the journal's records names, in the game folder as it is
    /// now.
    pub(super) fn located(&self, recorded: String) -> PathBuf
    {
        let path = PathBuf::from(recorded);
        return match &self.relocation
        {
            Some(relocation) => relocation.relocate(path),
            None => path,
        };
    }
}

pub(super) fn split_escaped_fields(value: &str) -> Vec<String>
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
