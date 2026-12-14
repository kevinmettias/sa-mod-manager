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
