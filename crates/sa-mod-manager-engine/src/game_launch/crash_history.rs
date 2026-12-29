//! Every crash of a game that Windows still has in its log: when and where it
//! happened, whose file that was, and what each left behind on the disk.
//!
//! The way a run ended does not tell all of it. A game that a launcher started for
//! the manager crashes unseen, and what is seen is a number.

use super::crash_dumps::{crash_dump_folder, game_program_names, shared_crash_dump_folder};
use super::crash_report::callers::{CrashWay, read_way};
use super::crash_report::event_log::{LoggedCrash, every_crash};
use super::crash_report::{dump_name_parts, exception_name};
use crate::prelude::{Path, PathBuf, state_directory};
use std::time::UNIX_EPOCH;

/// Two events of one program within this time are one crash: what handles the first
/// can crash as well.
const ONE_CRASH_SECONDS: u64 = 300;
/// How long before and after a crash the files of it are written.
const DUMP_BEFORE: u64 = 30 * 60;
const DUMP_AFTER: u64 = 30 * 60;
/// A report can be asked for later on.
const REPORT_AFTER: u64 = 24 * 60 * 60;

/// Windows puts a file at another place at each start, but always at a multiple of
/// this. What is left of an address below it stays the same.
const PLACES_APART: u64 = 0x1_0000;
/// The name that Windows gives memory without a file.
const NO_FILE: &str = "unknown";

/// Whose code a crash happened in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CrashedIn
{
    /// The program of the game itself.
    GameProgram,
    /// Another file of the folder that the game ran from, by its path from there with
    /// `/` between the folders.
    GameFile(String),
    /// A part of Windows. What called it gave it something it could not work with.
    Windows,
    /// The driver of the graphics card, or of other hardware.
    Driver,
    /// A file of another program that was loaded into the game.
    OtherProgram(PathBuf),
    /// Memory that no loaded file lies in.
    NoFile,
}

/// What a crash left on the disk.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CrashFiles
{
    /// The report of the manager, a text.
    pub report: Option<PathBuf>,
    /// The memory of the game when it crashed.
    pub dump: Option<PathBuf>,
    /// The memory of the game when it no longer answered, before that.
    pub hang_dump: Option<PathBuf>,
}

impl CrashFiles
{
    pub fn is_empty(&self) -> bool
    {
        return self.report.is_none() && self.dump.is_none() && self.hang_dump.is_none();
    }
}

/// One crash of the game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordedCrash
{
    pub at_unix: u64,
    pub program: String,
    pub pid: u32,
    pub ran_for_seconds: Option<u64>,
    pub code: u32,
    /// The file it happened in; `unknown` for [`CrashedIn::NoFile`].
    pub module: String,
    pub offset: u64,
    pub within: CrashedIn,
    pub files: CrashFiles,
}

impl RecordedCrash
{
    /// Whether both happened at the same place of the same file. Memory without a file
    /// has no such place; there the end of the address tells it.
    pub fn is_same_place(&self, other: &Self) -> bool
    {
        if self.within == CrashedIn::NoFile || other.within == CrashedIn::NoFile
        {
            return self.within == other.within && self.code == other.code && self.offset % PLACES_APART == other.offset % PLACES_APART;
        }
        return self.offset == other.offset && self.module.eq_ignore_ascii_case(&other.module);
    }

    /// What went wrong, as programs name it: `an access violation`.
    pub fn exception(&self) -> &'static str
    {
        return exception_name(self.code);
    }

    /// The place as those who write mods look it up: `Skylark.exe+0x1b27b9`.
    pub fn place(&self) -> String
    {
        return match self.within
        {
            CrashedIn::NoFile => format!("{:#x}", self.offset),
            _ => format!("{}+{:#x}", self.module, self.offset),
        };
    }
}

/// The crashes of the game in `game_root`, the newest first. None where Windows has
/// no log to read.
pub fn recorded_crashes(game_root: &Path) -> Vec<RecordedCrash>
{
    let programs = game_program_names(game_root);
    if programs.is_empty()
    {
        return Vec::new();
    }
    let logged = every_crash(&programs);
    if logged.is_empty()
    {
        return Vec::new();
    }
    let mut folders = vec![crash_dump_folder()];
    folders.extend(shared_crash_dump_folder());
    let logs = state_directory(game_root).join("logs");
    folders.extend([logs.join("crashes"), logs]);
    return crashes_of(logged, game_root, &files_in(&folders));
}

/// A file that a crash may have left.
struct LeftFile
{
    path: PathBuf,
    name: String,
    written_unix: u64,
}

fn files_in(folders: &[PathBuf]) -> Vec<LeftFile>
{
    let entries = folders.iter().filter_map(|folder| return std::fs::read_dir(folder).ok()).flatten().flatten();
    return entries
        .filter_map(|entry| {
            let written = entry.metadata().ok().filter(std::fs::Metadata::is_file)?.modified().ok()?;
            return Some(LeftFile {
                path: entry.path(),
                name: entry.file_name().to_string_lossy().into_owned(),
                written_unix: written.duration_since(UNIX_EPOCH).ok()?.as_secs(),
            });
        })
        .collect();
}

/// The logged crashes, the newest first, as those of the game in `game_root`.
fn crashes_of(logged: Vec<LoggedCrash>, game_root: &Path, left: &[LeftFile]) -> Vec<RecordedCrash>
{
    let mut crashes: Vec<RecordedCrash> = Vec::new();
    // The oldest first: the crash that came first is the one to tell of.
    for crash in logged.into_iter().rev()
    {
        // The same game can lie in another folder too.
        let is_of_game = crash.program_path.is_empty() || path_inside(game_root, &crash.program_path).is_some();
        let is_known = crashes.iter().any(|known| {
            return known.pid == crash.pid && known.program == crash.program && crash.at_unix.abs_diff(known.at_unix) <= ONE_CRASH_SECONDS;
        });
        if !is_of_game || is_known
        {
            continue;
        }
        let files = files_of(&crash, left);
        crashes.push(RecordedCrash {
            within: crashed_in(&crash, game_root),
            at_unix: crash.at_unix,
            program: crash.program,
            pid: crash.pid,
            ran_for_seconds: crash.ran_for_seconds,
            code: crash.code,
            module: crash.module,
            offset: crash.offset,
            files,
        });
    }
    crashes.sort_by_key(|crash| return std::cmp::Reverse(crash.at_unix));
    return crashes;
}

/// `path` from `folder` on, with `/` between the folders, when it lies in there.
fn path_inside(folder: &Path, path: &str) -> Option<String>
{
    let slashed = |text: &str| return text.replace('\\', "/");
    let folder = slashed(&folder.to_string_lossy());
    let folder = folder.trim_end_matches('/');
    let path = slashed(path);
    let (start, rest) = path.split_at_checked(folder.len())?;
    return start.eq_ignore_ascii_case(folder).then(|| return rest.strip_prefix('/').map(str::to_string)).flatten();
}

/// Read from a dump who called whom on the way to its crash.
pub fn way_to_crash(dump: &Path, game_root: &Path) -> Result<CrashWay, String>
{
    let name = |path: &str| return path.rsplit(['\\', '/']).next().unwrap_or(path).to_string();
    return read_way(dump, &|module_path, program_path| {
        let file = LoggedCrash { module: name(module_path), module_path: module_path.to_string(), program: name(program_path), program_path: program_path.to_string(), ..LoggedCrash::default() };
        return crashed_in(&file, game_root);
    });
}

fn crashed_in(crash: &LoggedCrash, game_root: &Path) -> CrashedIn
{
    if crash.module.is_empty() || crash.module.eq_ignore_ascii_case(NO_FILE)
    {
        return CrashedIn::NoFile;
    }
    if crash.module.eq_ignore_ascii_case(&crash.program)
    {
        return CrashedIn::GameProgram;
    }
    // An isolated copy of the game lies inside the game folder, so its own folder is asked first.
    let ran_from = Path::new(&crash.program_path).parent().filter(|folder| return !folder.as_os_str().is_empty());
    let from_there = ran_from.and_then(|folder| return path_inside(folder, &crash.module_path));
    if let Some(path) = from_there.or_else(|| return path_inside(game_root, &crash.module_path))
    {
        return CrashedIn::GameFile(path);
    }
    let windows = std::env::var_os("SystemRoot").map_or_else(|| return PathBuf::from(r"C:\Windows"), PathBuf::from);
    return match path_inside(&windows, &crash.module_path)
    {
        Some(path) if path.to_ascii_lowercase().contains("driverstore/") => CrashedIn::Driver,
        Some(_) => CrashedIn::Windows,
        None if crash.module_path.is_empty() => CrashedIn::GameFile(crash.module.clone()),
        None => CrashedIn::OtherProgram(PathBuf::from(&crash.module_path)),
    };
}

/// The program and the process that a file with `start` before its name is about, as
/// the manager names it: `hang-skylark-7-1700000000.dmp`, `crash-1700000000-skylark-7.txt`.
fn is_named_for(name: &str, start: &str, crash: &LoggedCrash) -> bool
{
    let Some(rest) = name.strip_prefix(start) else
    {
        return false;
    };
    let Some((rest, _)) = rest.rsplit_once('.') else
    {
        return false;
    };
    let program = crash.program.get(..crash.program.len().saturating_sub(".exe".len())).unwrap_or_default().to_ascii_lowercase();
    return format!("-{}-", rest.to_ascii_lowercase()).contains(&format!("-{program}-{}-", crash.pid));
}

fn files_of(crash: &LoggedCrash, left: &[LeftFile]) -> CrashFiles
{
    let newest = |after: u64, is_wanted: &dyn Fn(&str) -> bool| {
        let times = crash.at_unix.saturating_sub(DUMP_BEFORE)..=crash.at_unix.saturating_add(after);
        let fitting = left.iter().filter(|file| return times.contains(&file.written_unix) && is_wanted(&file.name));
        return fitting.max_by_key(|file| return file.written_unix).map(|file| return file.path.clone());
    };
    return CrashFiles {
        report: newest(REPORT_AFTER, &|name| return is_named_for(name, "crash-", crash)),
        dump: newest(DUMP_AFTER, &|name| {
            return dump_name_parts(name).is_some_and(|(program, pid)| return pid == crash.pid && program.eq_ignore_ascii_case(&crash.program));
        }),
        hang_dump: newest(DUMP_AFTER, &|name| return is_named_for(name, "hang-", crash)),
    };
}

#[cfg(test)]
mod tests;
