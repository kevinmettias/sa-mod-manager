//! A report of a game that crashed during a launch: what Windows recorded (the exception, the module and offset, the memory it touched, the dump), who had the screen while it ran, and the logs the game wrote, in one file beside the game's log, with a short summary for the error the player sees.
//!
//! A crash used to leave only "exit code 0xc0000005": the dump, if Windows
//! wrote one, sat among other programs' dumps until they pushed it out, and the
//! game's own log of the crash was in a folder nobody looked at.

use crate::prelude::{Path, PathBuf, log_debug, log_warn, state_directory, unix_now};
use std::time::UNIX_EPOCH;

pub(super) mod callers;
pub(super) mod event_log;
mod minidump;

/// How many crash reports a game's log folder keeps.
const REPORTS_KEPT: usize = 20;
/// How many of a game log's last lines a report copies.
const LOG_LINES_COPIED: usize = 200;
/// Leeway between the clocks of the launch, Windows' log and the dump's file.
const CLOCK_LEEWAY_SECONDS: u64 = 5;

/// What the player is told about a crash, and where the report is.
#[derive(Clone, Debug)]
pub struct CrashSummary
{
    /// One line: the program, what it hit and where, and when.
    pub headline: String,
    pub report: PathBuf,
    pub dump: Option<PathBuf>,
    /// Whether Windows is set to write a full dump of this program.
    pub full_dumps: bool,
}

impl CrashSummary
{
    /// The lines added to the error a crashed launch shows.
    pub fn message(&self) -> String
    {
        let mut lines = vec![self.headline.clone(), format!("crash report: {}", self.report.display())];
        match &self.dump
        {
            Some(dump) => lines.push(format!("memory dump: {}", dump.display())),
            None => lines.push("no memory dump was written".to_string()),
        }
        if !self.full_dumps
        {
            lines.push(
                "to have Windows save the game's whole memory at its next crash, run `sa-mod-manager crash-dumps enable` once (it asks for administrator rights)"
                    .to_string(),
            );
        }
        return lines.join("\n");
    }
}

/// What is known of one crash.
struct CrashFacts
{
    program: String,
    pid: u32,
    code: u32,
    /// `module+0xoffset`, or the bare address when no module holds it.
    location: String,
    access: Option<minidump::Access>,
    /// How long the program ran before it crashed, when that is known.
    ran_for_seconds: Option<u64>,
    dump: Option<PathBuf>,
    /// Where the facts came from, for the report.
    source: &'static str,
}

/// Look for a crash of the game's programs since `started_unix` and, when
/// there is one, write its report and return what the player is told.
/// `runtime_root` is the folder the game ran from (an environment's, or the
/// game folder), whose logs the report copies. Nothing found is `None`: the
/// game ended without a crash Windows saw.
pub fn report_crash_since(game_root: &Path, runtime_root: &Path, profile: &str, started_unix: u64) -> Option<CrashSummary>
{
    let programs = super::crash_dumps::game_program_names(game_root);
    if programs.is_empty()
    {
        return None;
    }
    let facts = crash_from_dumps(&programs, started_unix).or_else(|| crash_from_event_log(&programs, started_unix))?;
    let full_dumps = super::crash_dumps::crash_dump_settings(game_root)
        .iter()
        .any(|setting| setting.program.eq_ignore_ascii_case(&facts.program) && setting.is_ready());
    let headline = headline(&facts);
    let text = report_text(&facts, &headline, profile, runtime_root, started_unix);
    let report = write_report(game_root, &facts, started_unix, &text)?;
    log_debug!("{headline}; crash report: {}", report.display());
    return Some(CrashSummary { headline, report, dump: facts.dump, full_dumps });
}

/// The newest dump of one of `programs` written since the launch, read. One
/// Windows put in the folder every program shares is moved into the manager's
/// own, where other programs' crashes cannot push it out.
fn crash_from_dumps(programs: &[String], started_unix: u64) -> Option<CrashFacts>
{
    let ours = super::crash_dumps::crash_dump_folder();
    let mut folders = vec![ours.clone()];
    folders.extend(super::crash_dumps::shared_crash_dump_folder());
    let since = started_unix.saturating_sub(CLOCK_LEEWAY_SECONDS);
    let mut found: Vec<(u64, PathBuf, String, u32)> = Vec::new();
    for folder in &folders
    {
        let Ok(entries) = std::fs::read_dir(folder) else
        {
            continue;
        };
        for entry in entries.flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            let Some((program, pid)) = dump_name_parts(&name) else
            {
                continue;
            };
            if !programs.iter().any(|known| known.eq_ignore_ascii_case(&program))
            {
                continue;
            }
            let written = entry
                .metadata()
                .and_then(|metadata| metadata.modified())
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |elapsed| elapsed.as_secs());
            if written >= since
            {
                found.push((written, entry.path(), program, pid));
            }
        }
    }
    found.sort_by(|left, right| right.0.cmp(&left.0));
    let (_, mut path, program, pid) = found.into_iter().next()?;
    if path.parent() != Some(ours.as_path())
        && std::fs::create_dir_all(&ours).is_ok()
        && let Some(name) = path.file_name()
    {
        let kept = ours.join(name);
        if std::fs::rename(&path, &kept).is_ok()
        {
            path = kept;
        }
    }
    let facts = match minidump::read_fault(&path)
    {
        Ok(fault) => CrashFacts {
            program,
            pid,
            code: fault.code,
            location: match (&fault.module, fault.offset)
            {
                (Some(module), Some(offset)) => format!("{module}+{offset:#x}"),
                _ => format!("{:#x}", fault.address),
            },
            access: fault.access,
            ran_for_seconds: fault.ran_for_seconds,
            dump: Some(path),
            source: "the memory dump Windows wrote",
        },
        Err(err) =>
        {
            log_warn!("could not read the crash dump {}: {err}", path.display());
            CrashFacts {
                program,
                pid,
                code: 0,
                location: "unknown (the dump could not be read)".to_string(),
                access: None,
                ran_for_seconds: None,
                dump: Some(path),
                source: "the name of the dump Windows wrote",
            }
        }
    };
    return Some(facts);
}

/// `program.exe.1234.dmp`, Windows' name for a crash dump, as its parts.
pub(super) fn dump_name_parts(name: &str) -> Option<(String, u32)>
{
    let stem = name.strip_suffix(".dmp").or_else(|| name.strip_suffix(".DMP"))?;
    let (program, pid) = stem.rsplit_once('.')?;
    return Some((program.to_string(), pid.parse().ok()?));
}

fn crash_from_event_log(programs: &[String], started_unix: u64) -> Option<CrashFacts>
{
    let look_back = unix_now().saturating_sub(started_unix).saturating_add(CLOCK_LEEWAY_SECONDS).saturating_mul(1000);
    let crash = event_log::crashes_within(look_back, programs).into_iter().next()?;
    return Some(CrashFacts {
        program: crash.program,
        pid: crash.pid,
        code: crash.code,
        location: format!("{}+{:#x}", crash.module, crash.offset),
        access: None,
        ran_for_seconds: None,
        dump: None,
        source: "Windows' Application log",
    });
}

/// How a game that crashed ended: `crashed with an access violation (0xc0000005)`.
/// Nothing for a code that a program can end with by itself.
pub fn crash_in_words(exit_code: i32) -> Option<String>
{
    let code = u32::from_ne_bytes(exit_code.to_ne_bytes());
    if code == STOPPED_RESPONDING
    {
        return Some("stopped responding and was closed".to_string());
    }
    let name = exception_name(code);
    return (name != UNNAMED_EXCEPTION).then(|| return format!("crashed with {name} ({code:#x})"));
}

/// The code Windows ends a program with that no longer answers.
const STOPPED_RESPONDING: u32 = 0xCFFF_FFFF;

const UNNAMED_EXCEPTION: &str = "an exception";

/// The name of an exception code, for the codes a crashed game ends with.
pub(super) fn exception_name(code: u32) -> &'static str
{
    return match code
    {
        0xC000_0005 => "an access violation",
        0xC000_0006 => "a failed read of paged-out memory",
        0xC000_001D => "an illegal instruction",
        0xC000_0094 => "an integer division by zero",
        0xC000_00FD => "a stack overflow",
        0xC000_0135 => "a missing DLL",
        0xC000_0142 => "a DLL that failed to start",
        0xC000_0374 => "heap corruption",
        0xC000_0409 => "a stack buffer overrun or fail-fast exit",
        0x8000_0003 => "a breakpoint",
        0xE06D_7363 => "an unhandled C++ exception",
        _ => UNNAMED_EXCEPTION,
    };
}

fn headline(facts: &CrashFacts) -> String
{
    let access = match facts.access
    {
        Some(minidump::Access::Read(address)) => format!(" reading {address:#x}"),
        Some(minidump::Access::Write(address)) => format!(" writing {address:#x}"),
        Some(minidump::Access::Execute(address)) => format!(" running code at {address:#x}"),
        None => String::new(),
    };
    let when = facts.ran_for_seconds.map_or_else(String::new, |seconds| format!(", {seconds} s after it started"));
    return format!(
        "the game crashed: {} (process {}) hit {} ({:#010x}){access} at {}{when}",
        facts.program,
        facts.pid,
        exception_name(facts.code),
        facts.code,
        facts.location
    );
}

fn report_text(facts: &CrashFacts, headline: &str, profile: &str, runtime_root: &Path, started_unix: u64) -> String
{
    let mut text = String::new();
    text.push_str(&format!("{headline}\n\n"));
    text.push_str(&format!("profile: {profile}\nran from: {}\n", runtime_root.display()));
    text.push_str(&format!("launched: {}\nreported: {}\n", crate::prelude::human_datetime(started_unix), crate::prelude::human_datetime(unix_now())));
    text.push_str(&format!("facts from: {}\n", facts.source));
    match &facts.dump
    {
        Some(dump) => text.push_str(&format!("memory dump: {}\n", dump.display())),
        None => text.push_str("memory dump: none\n"),
    }
    if let Some(dump) = &facts.dump
    {
        text.push_str(&way_text(dump, runtime_root));
    }
    text.push_str("\nwho had the screen while the game ran (times since the launch):\n");
    let started_ms = started_unix.saturating_mul(1000);
    let changes = super::focus_watch::focus_changes_since(started_ms);
    if changes.is_empty()
    {
        text.push_str("  no change was seen: the game kept the screen, or nothing watched it\n");
    }
    for change in changes
    {
        let at = change.unix_ms.saturating_sub(started_ms);
        text.push_str(&format!("  +{}.{:03} s  {}\n", at / 1000, at % 1000, change.describe()));
    }
    let context = crate::game::GameContext::resolve(runtime_root);
    for log in context.runtime_logs().unwrap_or_default()
    {
        let path = runtime_root.join(&log.path);
        let Ok(metadata) = std::fs::metadata(&path) else
        {
            continue;
        };
        let written = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |elapsed| elapsed.as_secs());
        if written.saturating_add(CLOCK_LEEWAY_SECONDS) < started_unix
        {
            continue;
        }
        let Ok(bytes) = std::fs::read(&path) else
        {
            continue;
        };
        let content = String::from_utf8_lossy(&bytes);
        let lines: Vec<&str> = content.lines().collect();
        let from = lines.len().saturating_sub(LOG_LINES_COPIED.max(log.lines));
        text.push_str(&format!("\n--- {} (last {} lines) ---\n", log.path, lines.len().saturating_sub(from)));
        for line in lines.iter().skip(from)
        {
            text.push_str(line);
            text.push('\n');
        }
    }
    return text;
}

/// The way to the crash for the report: the instruction, the registers, and who called whom.
fn way_text(dump: &Path, runtime_root: &Path) -> String
{
    let way = match super::crash_history::way_to_crash(dump, runtime_root)
    {
        Ok(way) => way,
        Err(err) =>
        {
            log_warn!("could not read who called whom in {}: {err}", dump.display());
            return String::new();
        }
    };
    return format!("\n{}", way.in_lines().join("\n")) + "\n";
}

/// Write the report under the game's log folder and keep the newest
/// [`REPORTS_KEPT`].
fn write_report(game_root: &Path, facts: &CrashFacts, started_unix: u64, text: &str) -> Option<PathBuf>
{
    let folder = state_directory(game_root).join("logs").join("crashes");
    if let Err(err) = std::fs::create_dir_all(&folder)
    {
        log_warn!("could not create {}: {err}", folder.display());
        return None;
    }
    let program = facts.program.trim_end_matches(".exe").trim_end_matches(".EXE");
    let path = folder.join(format!("crash-{started_unix}-{program}-{}.txt", facts.pid));
    if let Err(err) = std::fs::write(&path, text)
    {
        log_warn!("could not write the crash report {}: {err}", path.display());
        return None;
    }
    let mut reports: Vec<PathBuf> = std::fs::read_dir(&folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|extension| extension == "txt"))
                .collect()
        })
        .unwrap_or_default();
    reports.sort();
    while reports.len() > REPORTS_KEPT
    {
        let oldest = reports.remove(0);
        if let Err(err) = std::fs::remove_file(&oldest)
        {
            log_warn!("could not remove the old crash report {}: {err}", oldest.display());
            break;
        }
    }
    return Some(path);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn only_the_codes_of_a_crash_are_told_as_one()
    {
        assert_eq!(crash_in_words(-1_073_741_819).as_deref(), Some("crashed with an access violation (0xc0000005)"));
        assert_eq!(crash_in_words(-805_306_369).as_deref(), Some("stopped responding and was closed"));
        assert_eq!(crash_in_words(3), None);
        assert_eq!(crash_in_words(-1), None, "a program may end with that by itself");
    }

    #[test]
    fn windows_dump_names_give_the_program_and_its_process()
    {
        assert_eq!(dump_name_parts("gta-sa.exe.29472.dmp"), Some(("gta-sa.exe".to_string(), 29472)));
        assert_eq!(dump_name_parts("Skylark.exe.7.DMP"), Some(("Skylark.exe".to_string(), 7)));
        assert_eq!(dump_name_parts("hang-skylark-7-1.dmp"), None);
        assert_eq!(dump_name_parts("notes.txt"), None);
    }

    #[test]
    fn the_headline_says_what_the_game_hit_where_and_when()
    {
        let facts = CrashFacts {
            program: "Skylark.exe".to_string(),
            pid: 29472,
            code: 0xC000_0005,
            location: "Skylark.exe+0x1b27b9".to_string(),
            access: Some(minidump::Access::Read(0x2F44_100C)),
            ran_for_seconds: Some(391),
            dump: None,
            source: "test",
        };
        assert_eq!(
            headline(&facts),
            "the game crashed: Skylark.exe (process 29472) hit an access violation (0xc0000005) reading 0x2f44100c at Skylark.exe+0x1b27b9, 391 s after it started"
        );
        let summary = CrashSummary { headline: "h".to_string(), report: PathBuf::from("r.txt"), dump: None, full_dumps: false };
        let message = summary.message();
        assert!(message.contains("no memory dump was written"), "{message}");
        assert!(message.contains("crash-dumps enable"), "{message}");
    }
}
