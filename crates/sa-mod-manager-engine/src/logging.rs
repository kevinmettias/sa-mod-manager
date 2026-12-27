// check-test-coverage: allow-untested The tests in this file exercise these units and are named for the behavior they guarantee, not for each function they touch.
use crate::prelude::*;

/// Numeric severities, used for both the enum and the reversed mapping.
const INFO_LEVEL: u8 = 2;
const DEBUG_LEVEL: u8 = 3;
const TRACE_LEVEL: u8 = 4;
// this lock guards leaf state and is never taken while another lock is held, so a standard mutex has no ordering relationship to the workspace lock
use std::sync::Mutex;
use std::sync::atomic::{AtomicU8, Ordering};

/// Severity of a diagnostic message. Ordered so `Error` is the most severe and
/// always shown; higher variants are progressively more verbose.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level
{
    Error = 0,
    Warn = 1,
    Info = INFO_LEVEL as isize,
    Debug = DEBUG_LEVEL as isize,
    Trace = TRACE_LEVEL as isize,
}

impl Level
{
    fn label(self) -> &'static str
    {
        return match self {
            Level::Error => "ERROR",
            Level::Warn => "WARN",
            Level::Info => "INFO",
            Level::Debug => "DEBUG",
            Level::Trace => "TRACE",
        };
    }

    fn from_u8(value: u8) -> Self
    {
        return match value {
            0 => Level::Error,
            1 => Level::Warn,
            INFO_LEVEL => Level::Info,
            DEBUG_LEVEL => Level::Debug,
            _ => Level::Trace,
        };
    }

    /// Parse a config `log_level` name, ignoring case; unrecognized names yield
    /// `None` so the caller can fall back to the default.
    pub fn from_name(name: &str) -> Option<Self>
    {
        // dispatch-table: allow: log level configuration vocabulary
        return match name.trim().to_ascii_lowercase().as_str() {
            "error" => Some(Level::Error),
            "warn" | "warning" => Some(Level::Warn),
            "info" => Some(Level::Info),
            "debug" => Some(Level::Debug),
            "trace" => Some(Level::Trace),
            _ => None,
        };
    }
}

/// Messages at or below the console level are printed to stderr. Defaults to
/// `Info`; `--verbose`/`--quiet` adjust it.
// scope: allow: the logger is the process's one diagnostic sink, set once at startup and read by every caller
static CONSOLE_LEVEL: AtomicU8 = AtomicU8::new(Level::Info as u8);

/// The persistent log file, under the state directory of the game folder the
/// process last opened it for. `None` until [`open_log_file`] succeeds.
// scope: allow: the logger owns the process's one open log file, opened and closed only by its own functions
static LOG_FILE: Mutex<Option<OpenLog>> = Mutex::new(None);

/// An open log file and the path it was opened at.
struct OpenLog
{
    path: PathBuf,
    file: fs::File,
}

/// The log file captures this level and below regardless of console verbosity,
/// so a quiet console still leaves a full diagnostic trail on disk.
const FILE_LEVEL: Level = Level::Debug;

pub fn set_console_level(level: Level)
{
    // atomic-ordering: allow: console level is a standalone byte, not a data publication signal
    CONSOLE_LEVEL.store(level as u8, Ordering::Relaxed);
}

/// Open the persistent log under a game folder's state directory. The standard
/// entry point for commands that operate on a game root.
pub fn open_for_game_root(game_root: &Path)
{
    open_log_file(
        &state_directory(game_root)
            .join("logs")
            .join("sa-mod-manager.log"),
    );
}

/// Open the persistent log file (append). A repeat call for the same file keeps
/// it; a call for another file switches to it, since the window moves between
/// game folders in one process and each game's diagnostics belong in its own
/// log. A file that cannot be opened ends file logging rather than leaving the
/// previous game's log to collect them. I/O failures are otherwise ignored so
/// logging never breaks a command.
pub(crate) fn open_log_file(path: &Path)
{
    open_log_file_in(&LOG_FILE, path);
}

fn open_log_file_in(slot: &Mutex<Option<OpenLog>>, path: &Path)
{
    let Ok(mut guard) = slot.lock() else {
        return;
    };
    if guard.as_ref().is_some_and(|open| open.path == path)
    {
        return;
    }
    *guard = None;
    if let Some(parent) = path.parent()
    {
        if let Err(err) = fs::create_dir_all(parent)
        {
            eprintln!("WARN: could not create log directory {}: {err}", parent.display());
        }
    }
    has_rotated_if_over_limit(path, MAX_LOG_BYTES);
    if let Ok(file) = fs::OpenOptions::new().create(true).append(true).open(path)
    {
        *guard = Some(OpenLog {
            path: path.to_path_buf(),
            file,
        });
    }
}

/// Roll the log over once it passes this size, keeping one `.1` backup, so the
/// diagnostic trail is bounded to roughly twice this on disk.
const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

/// If `path` is larger than `max_bytes`, move it to its `.1` backup (replacing
/// any previous backup) so the next open starts fresh. Returns whether it
/// rotated. All I/O errors are treated as "did not rotate".
fn has_rotated_if_over_limit(path: &Path, max_bytes: u64) -> bool
{
    let size = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
    if size <= max_bytes
    {
        return false;
    }
    let backup = log_backup_path(path);
    if let Err(err) = fs::remove_file(&backup)
        && err.kind() != io::ErrorKind::NotFound
    {
        eprintln!("WARN: could not remove old log backup {}: {err}", backup.display());
        return false;
    }
    return fs::rename(path, &backup).is_ok();
}

/// The rotated-backup path for a log file (`<name>.1`).
fn log_backup_path(path: &Path) -> PathBuf
{
    let mut name = path.as_os_str().to_owned();
    name.push(".1");
    return PathBuf::from(name);
}

/// Emit a diagnostic. Console output goes to stderr (keeping stdout clean for
/// command results); the log file additionally captures it with a timestamp.
pub fn record_log_message_arguments(level: Level, args: fmt::Arguments)
{
    if level <= console_level()
    {
        eprintln!("{args}");
    }
    if level <= FILE_LEVEL
    {
        write_log_message_arguments_to_file(level, args);
    }
}

fn console_level() -> Level
{
    // atomic-ordering: allow: loading the standalone console level does not synchronize other state
    return Level::from_u8(CONSOLE_LEVEL.load(Ordering::Relaxed));
}

fn write_log_message_arguments_to_file(level: Level, args: fmt::Arguments)
{
    write_log_message_arguments_to_slot(&LOG_FILE, level, args);
}

fn write_log_message_arguments_to_slot(slot: &Mutex<Option<OpenLog>>, level: Level, args: fmt::Arguments)
{
    let Ok(mut guard) = slot.lock() else {
        return;
    };
    if let Some(OpenLog { file, .. }) = guard.as_mut()
    {
        // Human-readable UTC timestamp, matching how times are shown in the UI,
        // rather than a raw unix-seconds integer.
        let _ = writeln!(
            file,
            "{} {} {args}",
            human_datetime(unix_now()),
            level.label()
        );
    }
}

/// Write what the package layer had to skip to this log from now on.
pub fn record_package_warnings()
{
    sa_mod_manager_packages::warnings::send_warnings_to(|message| log_warn!("{message}"));
}

// the macro expands to one typed call or expression, so the type checker still checks the arguments at the call site
#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => { $crate::logging::record_log_message_arguments($crate::logging::Level::Error, format_args!($($arg)*)) };
}
// the macro expands to one typed call or expression, so the type checker still checks the arguments at the call site
#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => { $crate::logging::record_log_message_arguments($crate::logging::Level::Warn, format_args!($($arg)*)) };
}
// the macro expands to one typed call or expression, so the type checker still checks the arguments at the call site
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => { $crate::logging::record_log_message_arguments($crate::logging::Level::Info, format_args!($($arg)*)) };
}
// the macro expands to one typed call or expression, so the type checker still checks the arguments at the call site
#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => { $crate::logging::record_log_message_arguments($crate::logging::Level::Debug, format_args!($($arg)*)) };
}

pub use crate::{log_debug, log_error, log_info, log_warn};

mod shared_log;
pub use shared_log::{install_panic_recorder, record_command_failure, shared_log_directory};
pub(crate) use shared_log::record_shared_problem;

#[cfg(test)]
mod tests
{
    use super::*;

    /// Fixture values: the log file under judgment is what these name.
    const SAMPLE_ROTATE_LIMIT: u64 = 100;
    const SAMPLE_LOG_BYTES: usize = 150;

    const OVERSIZED_LOG_BYTES: usize = 200;
    #[test]
    fn rotate_moves_oversized_log_to_backup_and_replaces_prior_backup()
    {
        let dir = env::temp_dir().join(format!(
            "sa-mod-manager-log-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&dir)
            .expect("the test fixture is created before this assertion reads it");
        let log = dir.join("sa-mod-manager.log");
        let backup = log_backup_path(&log);

        // A small file is left in place.
        fs::write(&log, b"tiny")
            .expect("the test fixture is created before this assertion reads it");
        assert!(!has_rotated_if_over_limit(&log, SAMPLE_ROTATE_LIMIT));
        assert!(log.exists());
        assert!(!backup.exists());

        // An oversized file is moved to `.1` so the next open starts fresh.
        fs::write(&log, vec![b'x'; OVERSIZED_LOG_BYTES])
            .expect("the test fixture is created before this assertion reads it");
        assert!(has_rotated_if_over_limit(&log, SAMPLE_ROTATE_LIMIT));
        assert!(!log.exists());
        assert_eq!(
            fs::read(&backup)
                .expect("the test fixture is created before this assertion reads it")
                .len(),
            OVERSIZED_LOG_BYTES
        );

        // A second rotation replaces the previous backup rather than piling up.
        fs::write(&log, vec![b'y'; SAMPLE_LOG_BYTES])
            .expect("the test fixture is created before this assertion reads it");
        assert!(has_rotated_if_over_limit(&log, SAMPLE_ROTATE_LIMIT));
        assert_eq!(
            fs::read(&backup)
                .expect("the test fixture is created before this assertion reads it")
                .first(),
            Some(&b'y')
        );

        fs::remove_dir_all(&dir)
            .expect("the test fixture is created before this assertion reads it");
    }

    #[test]
    fn the_log_follows_the_game_folder_the_process_works_in()
    {
        // The window switches between game folders in one process. The log
        // was opened once, under the first, so every later game's diagnostics
        // went into that game's log and its own stayed empty.
        let dir = env::temp_dir().join(format!(
            "sa-mod-manager-log-switch-{}-{}",
            std::process::id(),
            unix_now()
        ));
        let first = dir.join("First").join("sa-mod-manager.log");
        let second = dir.join("Second").join("sa-mod-manager.log");
        let slot = Mutex::new(None);

        open_log_file_in(&slot, &first);
        write_log_message_arguments_to_slot(&slot, Level::Info, format_args!("about the first game"));
        open_log_file_in(&slot, &second);
        write_log_message_arguments_to_slot(&slot, Level::Info, format_args!("about the second game"));
        drop(slot);

        let first_text = fs::read_to_string(&first).fixture("read the first log");
        let second_text = fs::read_to_string(&second).unwrap_or_default();
        assert!(first_text.contains("about the first game"), "{first_text}");
        assert!(!first_text.contains("about the second game"), "{first_text}");
        assert!(second_text.contains("about the second game"), "{second_text:?}");
        fs::remove_dir_all(&dir).fixture("remove fixture");
    }
}
