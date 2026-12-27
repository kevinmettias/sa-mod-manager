//! The install.lock record file: its path, the capped read, the key=value parse and the durable write of its fields.

// check-test-coverage: allow-untested The tests in install_lock/tests.rs exercise these units and are named for the behavior they guarantee, not for each function they touch.
use super::{Path, InstallLock, AppError, ErrorContext, read_capped, unescape_value, PathBuf, state_directory, fs, Write, escape_value, unix_now};

/// A lock file is small; 64 KiB is a generous read cap.
pub(super) const MAX_LOCK_BYTES: u64 = 64 * 1024;

pub(crate) fn read_install_lock(game_root: &Path) -> Result<Option<InstallLock>, AppError>
{
    let path = install_lock_path(game_root);
    if !path.exists()
    {
        return Ok(None);
    }
    // The lock is a handful of `key=value` lines; cap the read so a corrupt or
    // oversized file fails cleanly instead of being slurped whole.
    let text = read_capped(&path, MAX_LOCK_BYTES)
        .with_context(|| format!("read install lock {}", path.display()))?;
    return parse_install_lock(&text);
}

pub(super) fn parse_install_lock(text: &str) -> Result<Option<InstallLock>, AppError>
{
    let mut txid = None;
    let mut journal = None;
    let mut pid = None;
    let mut pid_start = None;
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("txid=")
        {
            txid = Some(unescape_value(value));
        }
        else if let Some(value) = line.strip_prefix("journal=")
        {
            journal = Some(PathBuf::from(unescape_value(value)));
        }
        else if let Some(value) = line.strip_prefix("pid=")
        {
            // A present-but-unparseable pid is corruption, not "no pid": collapsing
            // it to None would make a live install look dead and invite a second
            // install to trample it, so surface it loudly instead.
            pid = Some(parse_lock_number(LockNumberField { value, name: "pid" })?);
        }
        else if let Some(value) = line.strip_prefix("pid_start=")
        {
            pid_start = Some(parse_lock_number(LockNumberField {
                value,
                name: "pid_start",
            })?);
        }
    }
    // A lock missing its required identity fields is treated as "no lock": the
    // marker is written before any file is modified, so a crash mid-write leaves
    // an incomplete lock with nothing yet to roll back.
    return match (txid, journal) {
        (Some(txid), Some(journal)) => Ok(Some(InstallLock {
            txid,
            journal,
            pid,
            pid_start,
        })),
        _ => Ok(None),
    };
}

pub(super) fn parse_lock_number<Number>(field: LockNumberField<'_>) -> Result<Number, AppError>
where
    Number: std::str::FromStr,
    Number::Err: std::fmt::Debug,
{
    let value = field.value;
    let field = field.name;
    return value.trim().parse::<Number>().map_err(|err| {
        AppError::Usage(format!(
            "install lock is corrupt: `{field}` value `{}` is not a valid number; delete `install.lock` or run `recover`",
            value.trim()
        ))
        .context(format!("parse install lock `{field}` value: {err:?}"))
    });
}

pub(super) struct LockNumberField<'a>
{
    pub(super) value: &'a str,
    pub(super) name: &'a str,
}

pub(super) fn install_lock_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("install.lock");
}

pub(super) fn write_lock_fields(
    file: &mut fs::File,
    txid: &str,
    journal: &Path,
    pid: u32,
) -> Result<(), AppError>
{
    writeln!(file, "version=1")?;
    writeln!(file, "txid={}", escape_value(txid))?;
    writeln!(
        file,
        "journal={}",
        escape_value(&journal.display().to_string())
    )?;
    writeln!(file, "pid={pid}")?;
    if let Some(start) = crate::game_launch::current_program_start_ticks()
    {
        writeln!(file, "pid_start={start}")?;
    }
    writeln!(file, "created_unix={}", unix_now())?;
    // Persist the marker durably so a crash immediately after it is written is
    // still detectable as an interrupted install. We fsync the file's contents
    // but not the parent directory entry: this targets Windows/NTFS, whose
    // metadata is journaled, and Windows offers no reliable directory-fsync
    // (`FlushFileBuffers` on a directory handle is unsupported) — PostgreSQL and
    // SQLite skip directory fsync on Windows for the same reason.
    file.sync_all()?;
    return Ok(());
}

pub(super) fn ensure_lock_parent(path: &Path) -> Result<(), AppError>
{
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("create state directory {}", parent.display()))?;
    }
    return Ok(());
}
