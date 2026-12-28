//! Scanning library import manifests and install/run journals into the telemetry summary's per-mod rows and recent events.

use crate::views::mod_words::import_in_words;
use crate::views::moments::lasting;
use super::{Path, TelemetrySummary, AppError, fs, read_import_manifest, TelemetryEvent, read_capped, read_run_outcome_for_journal, RUN_RESULT_LAUNCH_FAILED, file_name, RunOutcome, unescape_value, RUN_RESULT_SUCCESS, ModTelemetry, PlayedRun};

/// The UI reads a log file up to 64 MiB and renders milliseconds as seconds.
pub(in crate::window) const MAX_LOG_BYTES: u64 = 64 * 1024 * 1024;

pub(in crate::window) const MILLIS_PER_SECOND: u64 = 1000;

/// Starts the part of a journal that rewrites the game's archives.
const ARCHIVE_EDITS: &str = "archive_edits=";

/// One mod file that became an archive entry: `mod|archive|entry|file`.
const ARCHIVE_ENTRY: &str = "archive_entry=";

pub(in crate::window) fn load_import_telemetry(
    state_root: &Path,
    summary: &mut TelemetrySummary,
) -> Result<(), AppError>
{
    let library_root = state_root.join("library");
    if !library_root.exists()
    {
        return Ok(());
    }
    for entry in fs::read_dir(library_root)?
    {
        let manifest = entry?.path().join("import.json");
        if !manifest.exists()
        {
            continue;
        }
        let import = read_import_manifest(&manifest)?;
        summary.imports = summary.imports.saturating_add(1);
        let id = if import.id.is_empty() {
            "imported mod".to_string()
        } else {
            import.id
        };
        let created_unix = import.imported_unix;
        upsert_mod_telemetry(summary, &id, |mod_row| {
            mod_row.imports = mod_row.imports.saturating_add(1);
            mod_row.last_seen_unix = mod_row.last_seen_unix.max(created_unix);
        });
        summary.recent_events.push(TelemetryEvent {
            created_unix,
            kind: "import".to_string(),
            title: id,
            detail: import_in_words(import.operation_count, import.entry_count),
            outcome: None,
            has_failed: false,
        });
    }
    return Ok(());
}

pub(in crate::window) fn load_journal_telemetry(
    state_root: &Path,
    summary: &mut TelemetrySummary,
) -> Result<(), AppError>
{
    let journals_root = state_root.join("journals");
    if !journals_root.exists()
    {
        return Ok(());
    }
    for entry in fs::read_dir(journals_root)?
    {
        let path = entry?.path();
        if !path.is_file()
        {
            continue;
        }
        // Journals are `key=value` lines, one per installed file; cap the read so
        // a corrupt/oversized journal can't blow up telemetry aggregation.
        let text = read_capped(&path, MAX_LOG_BYTES)?;
        summary.journals = summary.journals.saturating_add(1);
        let mode = telemetry_line_value(TelemetryLineKey { text: &text, key: "mode" }).unwrap_or_default();
        let created_unix = telemetry_line_value(TelemetryLineKey { text: &text, key: "created_unix" })
            .and_then(|value| value.parse().ok())
            .unwrap_or(0);
        let title = journal_title(&text, &path);
        if mode == "ephemeral-run"
        {
            let outcome = read_run_outcome_for_journal(state_root, &path);
            if outcome
                .as_ref()
                .map(|record| record.result == RUN_RESULT_LAUNCH_FAILED)
                .unwrap_or(false)
            {
                // A launch that never started was rolled back: count it as a
                // failed launch, not a run, and leave its undone file operations
                // out of the aggregates.
                summary.failed_launches = summary.failed_launches.saturating_add(1);
                summary.recent_events.push(TelemetryEvent {
                    created_unix,
                    kind: "launch failed".to_string(),
                    title,
                    detail: launch_failed_detail(outcome.as_ref()),
                    outcome: None,
                    has_failed: true,
                });
                continue;
            }
            summary.run_journals = summary.run_journals.saturating_add(1);
            add_run_mod_telemetry(summary, &text, created_unix);
            accumulate_journal_file_counts(summary, &text);
            let has_failed = outcome.as_ref().is_some_and(|record| return record.result != RUN_RESULT_SUCCESS && record.exit_code.is_some());
            summary.bad_ends = summary.bad_ends.saturating_add(usize::from(has_failed));
            summary.runs.push(PlayedRun {
                created_unix,
                profile: title.clone(),
                lasted: outcome.as_ref().and_then(|record| return record.duration_ms).map(|length| return length / MILLIS_PER_SECOND),
                has_failed,
                told: outcome.as_ref().map_or_else(|| return "It is not known how it ended".to_string(), outcome_status_phrase),
                is_now: false,
            });
            summary.recent_events.push(TelemetryEvent {
                created_unix,
                kind: "run".to_string(),
                title,
                detail: match outcome.as_ref().filter(|record| return !is_end_known(record))
                {
                    Some(record) => format!("{}  ·  {}", outcome_status_phrase(record), journal_event_detail(&text)),
                    None => journal_event_detail(&text),
                },
                outcome: outcome.as_ref().filter(|record| return is_end_known(record)).map(outcome_status_phrase),
                has_failed,
            });
        }
        else
        {
            summary.install_journals = summary.install_journals.saturating_add(1);
            add_install_mod_telemetry(summary, &text, created_unix);
            accumulate_journal_file_counts(summary, &text);
            summary.recent_events.push(TelemetryEvent {
                created_unix,
                kind: "install".to_string(),
                title,
                detail: journal_event_detail(&text),
                outcome: None,
                has_failed: false,
            });
        }
    }
    return Ok(());
}

pub(in crate::window) fn journal_title(text: &str, path: &Path) -> String
{
    return telemetry_line_value(TelemetryLineKey { text, key: "profile" })
        .or_else(|| telemetry_line_value(TelemetryLineKey { text, key: "package_id" }))
        .unwrap_or_else(|| file_name(&path.display().to_string()).to_string());
}

pub(in crate::window) fn launch_failed_detail(outcome: Option<&RunOutcome>) -> String
{
    return match outcome
    {
        Some(record) if !record.launch_args.is_empty() => {
            format!(
                "launch never started (args: {})",
                record.launch_args.join(" ")
            )
        }
        _ => "launch never started".to_string(),
    };
}

pub(in crate::window) fn add_run_mod_telemetry(summary: &mut TelemetrySummary, text: &str, created_unix: u64)
{
    let mut current_mod = None;
    for line in text.lines()
    {
        if let Some(value) = line.strip_prefix("profile_mod=")
        {
            let id = value
                .split('|')
                .next()
                .map(unescape_value)
                .unwrap_or_default();
            upsert_mod_telemetry(summary, &id, |mod_row| {
                mod_row.runs = mod_row.runs.saturating_add(1);
                mod_row.last_seen_unix = mod_row.last_seen_unix.max(created_unix);
            });
            current_mod = Some(id);
            continue;
        }
        if line.starts_with(ARCHIVE_EDITS)
        {
            // The archives are rewritten for all mods at once. Each entry line
            // names the mod its file came from.
            current_mod = None;
            continue;
        }
        if let Some(value) = line.strip_prefix(ARCHIVE_ENTRY)
        {
            let id = value.split('|').next().map(unescape_value).unwrap_or_default();
            upsert_mod_telemetry(summary, &id, |mod_row| mod_row.copied_files = mod_row.copied_files.saturating_add(1));
            continue;
        }
        let Some(id) = current_mod.as_deref() else {
            continue;
        };
        if line.starts_with("copy=")
        {
            upsert_mod_telemetry(summary, id, |mod_row| mod_row.copied_files = mod_row.copied_files.saturating_add(1));
        }
        else if line.starts_with("backup=")
        {
            upsert_mod_telemetry(summary, id, |mod_row| mod_row.overwritten_files = mod_row.overwritten_files.saturating_add(1));
        }
        else if line.starts_with("missing_source=")
        {
            upsert_mod_telemetry(summary, id, |mod_row| mod_row.missing_sources = mod_row.missing_sources.saturating_add(1));
        }
        else if line.starts_with("blocked_bootstrap=")
        {
            upsert_mod_telemetry(summary, id, |mod_row| mod_row.blocked_bootstrap = mod_row.blocked_bootstrap.saturating_add(1));
        }
    }
}

pub(in crate::window) fn accumulate_journal_file_counts(summary: &mut TelemetrySummary, text: &str)
{
    summary.copied_files = summary.copied_files.saturating_add(deployed_file_count(text));
    summary.new_files = summary.new_files.saturating_add(line_count(TelemetryLinePattern { text, pattern: "new=" }));
    summary.overwritten_files = summary.overwritten_files.saturating_add(line_count(TelemetryLinePattern { text, pattern: "backup=" }));
    summary.blocked_bootstrap = summary.blocked_bootstrap.saturating_add(line_count(TelemetryLinePattern { text, pattern: "blocked_bootstrap=" }));
    summary.missing_sources = summary.missing_sources.saturating_add(line_count(TelemetryLinePattern { text, pattern: "missing_source=" }));
}

/// How a run ended, where that was recorded, and then what was done with files.
/// Whether the game told how it ended, or was seen to.
fn is_end_known(outcome: &RunOutcome) -> bool
{
    return outcome.result == RUN_RESULT_SUCCESS || outcome.exit_code.is_some();
}

pub(in crate::window) fn add_install_mod_telemetry(summary: &mut TelemetrySummary, text: &str, created_unix: u64)
{
    let Some(package_id) = telemetry_line_value(TelemetryLineKey { text, key: "package_id" }) else {
        return;
    };
    let copies = deployed_file_count(text);
    let backups = line_count(TelemetryLinePattern { text, pattern: "backup=" });
    let missing = line_count(TelemetryLinePattern { text, pattern: "missing_source=" });
    let blocked = line_count(TelemetryLinePattern { text, pattern: "blocked_bootstrap=" });
    upsert_mod_telemetry(summary, &package_id, |mod_row| {
        mod_row.installs = mod_row.installs.saturating_add(1);
        mod_row.copied_files = mod_row.copied_files.saturating_add(copies);
        mod_row.overwritten_files = mod_row.overwritten_files.saturating_add(backups);
        mod_row.missing_sources = mod_row.missing_sources.saturating_add(missing);
        mod_row.blocked_bootstrap = mod_row.blocked_bootstrap.saturating_add(blocked);
        mod_row.last_seen_unix = mod_row.last_seen_unix.max(created_unix);
    });
}

/// How long a run lasted and how it ended: `Played 29 min`, `Crashed with an
/// access violation (0xc0000005) after 7 s`, `Ended with code 3 after 5 s`.
pub(in crate::window) fn outcome_status_phrase(outcome: &RunOutcome) -> String
{
    let lasted = outcome.duration_ms.map(|length| return lasting(length / MILLIS_PER_SECOND));
    let ended = match (outcome.result.as_str(), outcome.exit_code)
    {
        (RUN_RESULT_SUCCESS, _) => return lasted.map_or_else(|| return "Played".to_string(), |lasted| return format!("Played {lasted}")),
        (_, Some(code)) => crate::game_launch::crash_in_words(code).map_or_else(|| return format!("Ended with code {code}"), |words| return begun(&words)),
        (_, None) => "It is not known how it ended".to_string(),
    };
    return lasted.map_or_else(|| return ended.clone(), |lasted| return format!("{ended} after {lasted}"));
}

/// The words with a capital at the start.
fn begun(words: &str) -> String
{
    let mut letters = words.chars();
    return letters.next().map(|first| return first.to_uppercase().chain(letters).collect()).unwrap_or_default();
}

pub(in crate::window) struct TelemetryLinePattern<'a>
{
    pub(in crate::window) text: &'a str,
    pub(in crate::window) pattern: &'a str,
}

pub(in crate::window) struct TelemetryLineKey<'a>
{
    pub(in crate::window) text: &'a str,
    pub(in crate::window) key: &'a str,
}

pub(in crate::window) fn upsert_mod_telemetry(
    summary: &mut TelemetrySummary,
    id: &str,
    update: impl FnOnce(&mut ModTelemetry),
)
{
    if let Some(row) = summary.mod_history.iter_mut().find(|row| row.id == id)
    {
        update(row);
        return;
    }
    let mut row = ModTelemetry {
        id: id.to_string(),
        ..ModTelemetry::default()
    };
    update(&mut row);
    summary.mod_history.push(row);
}

pub(in crate::window) fn journal_event_detail(text: &str) -> String
{
    let copies = match deployed_file_count(text)
    {
        0 => "no file copied".to_string(),
        1 => "1 file copied".to_string(),
        count => format!("{count} files copied"),
    };
    // Only what there was any of: a line of noughts hides the one that matters.
    let others = [("backup=", "overwritten"), ("blocked_bootstrap=", "held back"), ("missing_source=", "missing")];
    let counts = others.map(|(pattern, name)| return (line_count(TelemetryLinePattern { text, pattern }), name));
    let told = counts.iter().filter(|(count, _)| return *count > 0).map(|(count, name)| return format!("{count} {name}"));
    return std::iter::once(copies).chain(told).collect::<Vec<String>>().join(", ");
}

/// The files a transaction put into the game, loose or into an archive. The copy
/// that swaps an edited archive in is not one of them.
fn deployed_file_count(text: &str) -> usize
{
    let loose = text
        .lines()
        .take_while(|line| return !line.starts_with(ARCHIVE_EDITS))
        .filter(|line| return line.starts_with("copy="))
        .count();
    return loose.saturating_add(line_count(TelemetryLinePattern { text, pattern: ARCHIVE_ENTRY }));
}

pub(in crate::window) fn line_count(pattern: TelemetryLinePattern<'_>) -> usize
{
    let text = pattern.text;
    let prefix = pattern.pattern;
    return text.lines().filter(|line| line.starts_with(prefix)).count();
}

pub(in crate::window) fn telemetry_line_value(query: TelemetryLineKey<'_>) -> Option<String>
{
    let text = query.text;
    let key = query.key;
    let prefix = format!("{key}=");
    return text.lines()
        .find_map(|line| line.strip_prefix(&prefix).map(unescape_value));
}
