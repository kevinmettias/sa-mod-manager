//! The last run: its journal findings and the `last-run` printout with log tails.

use super::in_words::how_it_ended;
use crate::reporting::local_datetime;
use super::{Path, AppError, collect_doctor_report, human_datetime, is_environment_session_newer, RUN_RESULT_SUCCESS, PathBuf, OsStr, fs, RunOutcome, Finding, state_directory, interrupted_install, FindingDraft, Severity, read_run_outcome_for_journal, read_capped, MAX_CONTROL_FILE_BYTES, RUN_RESULT_LAUNCH_FAILED, read_text_any_encoding_capped};

/// Print the last run with the two log tails, without requiring the full doctor.
pub fn print_last_run(game_root: &Path) -> Result<(), AppError>
{
    let report = collect_doctor_report(game_root)?;
    if let Some(root) = &report.environment_root
    {
        println!("environment: {root}");
    }
    if let Some(session) = &report.latest_session
    {
        println!(
            "latest environment session: {} state={} exit={:?} started={} updated={}",
            session.session_id,
            session.state,
            session.game.exit_code,
            human_datetime(session.started_unix),
            human_datetime(session.updated_unix)
        );
        println!(
            "session profile: {} save set: {} backend: {}",
            session.profile, session.save_set, session.backend
        );
        for note in &session.notes
        {
            println!("  note: {note}");
        }
    }
    else
    {
        println!("latest environment session: none");
    }
    let session_is_current = is_environment_session_newer(&report);
    if let Some(journal) = &report.latest_journal
    {
        if session_is_current
        {
            println!("latest journal (older than the environment session): {journal}");
        }
        else
        {
            println!("latest journal: {journal}");
        }
    }
    else
    {
        println!("latest journal: none");
    }
    match &report.last_run
    {
        Some(outcome) => println!(
            "last journaled run: {} exit={:?} duration={:?}ms",
            outcome.result, outcome.exit_code, outcome.duration_ms
        ),
        None => println!("last journaled run: none"),
    }
    if !session_is_current
        && let Some(outcome) = &report.last_run
        && outcome.result != RUN_RESULT_SUCCESS
    {
        println!("failed run profile: {}", outcome.profile);
        if let Some(journal) = &report.latest_journal
        {
            print_journal_mods(journal);
        }
    }
    // Log tails differ by runtime; an environment profile writes them in its
    // own tree, not the untouched install.
    let runtime_root = report
        .environment_root
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| game_root.to_path_buf());
    let context = crate::game::GameContext::resolve(&runtime_root);
    let log_files: Vec<(String, usize)> = context
        .runtime_logs()
        .unwrap_or_default()
        .into_iter()
        .map(|log| (log.path, log.lines))
        .collect();
    for (log_path, lines) in log_files
    {
        let path = runtime_root.join(&log_path);
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or(&log_path);
        print_tail(&path, name, lines);
    }
    return Ok(());
}

/// The mods a run applied, read from its journal, so a failed launch can be
/// narrowed to the profile it ran under.
pub(super) fn print_journal_mods(journal: &str)
{
    let Ok(text) = fs::read_to_string(journal) else {
        return;
    };
    let mut mods: Vec<String> = text
        .lines()
        .filter_map(|line| line.strip_prefix("profile_mod="))
        .filter_map(|value| value.split('|').next())
        .map(ToString::to_string)
        .collect();
    mods.sort();
    mods.dedup();
    if !mods.is_empty()
    {
        println!("mods in run: {}", mods.join(", "));
    }
}

/// `48 seconds`, `29 minutes` or `2 hours 5 minutes`.
fn played_for(milliseconds: u64) -> String
{
    let counted = |count: u64, one: &str| return if count == 1 { format!("1 {one}") } else { format!("{count} {one}s") };
    let seconds = milliseconds / 1000;
    let minutes = seconds / 60;
    return match (minutes / 60, minutes % 60)
    {
        (0, 0) => counted(seconds, "second"),
        (0, minutes) => counted(minutes, "minute"),
        (hours, 0) => counted(hours, "hour"),
        (hours, minutes) => format!("{} {}", counted(hours, "hour"), counted(minutes, "minute")),
    };
}

pub(super) struct RunFindings
{
    pub(super) latest_journal: Option<String>,
    pub(super) last_run: Option<RunOutcome>,
}

pub(super) fn collect_run_findings(
    game_root: &Path,
    findings: &mut Vec<Finding>,
) -> RunFindings
{
    let state = state_directory(game_root);
    if let Ok(Some(lock)) = interrupted_install(game_root)
    {
        FindingDraft::new(
            "install",
            "install.interrupted",
            Severity::Error,
            "An install was cut off",
        )
        .detail("Its files may be only partly in the game folder. What it replaced is kept.")
        .evidence(vec![format!("install {}", lock.txid), lock.journal.display().to_string()])
        .fix("Take it back with `recover`.")
        .push(findings);
    }
    let journal = latest_journal(&state.join("journals"));
    let Some(journal) = journal else {
        return RunFindings { latest_journal: None, last_run: None };
    };
    let journal_text = journal.display().to_string();
    let outcome = read_run_outcome_for_journal(&state, &journal);
    // Rollback marks a journal it finished: that run is out of the game folder,
    // whether or not it was ever launched.
    let cleaned_up = read_capped(&journal, MAX_CONTROL_FILE_BYTES)
        .is_ok_and(|content| crate::planning::is_journal_already_rolled_back(&content));
    match &outcome
    {
        Some(outcome) if outcome.result == RUN_RESULT_SUCCESS =>
        {
            FindingDraft::new(
                "run",
                "run.last_success",
                Severity::Info,
                "The last run ended well",
            )
            .fact("Last run", format!("{}, ended well", played_for(outcome.duration_ms.unwrap_or(0))))
            .detail(format!("The game ran for {}.", played_for(outcome.duration_ms.unwrap_or(0))))
            .evidence(vec![outcome.txid.clone()])
            .push(findings);
        }
        Some(outcome) =>
        {
            let severity = if outcome.result == RUN_RESULT_LAUNCH_FAILED
            {
                Severity::Error
            }
            else
            {
                Severity::Warning
            };
            let is_started = outcome.result != RUN_RESULT_LAUNCH_FAILED;
            let title = if is_started { "The last run ended with an error" } else { "The game could not be started" };
            FindingDraft::new("run", "run.last_failed", severity, title)
                .detail(if is_started { how_it_ended(outcome.exit_code.map(i64::from)) } else { "The last time you pressed Play, it did not begin to run.".to_string() })
                .evidence(vec![format!("run {} ({})", outcome.txid, outcome.result), journal_text.clone()])
                .fix(if cleaned_up
                {
                    "`last-run` shows the end of its logs. Its files are already out of the game folder."
                }
                else
                {
                    "`last-run` shows the end of its logs. Then take its files out of the game folder: \"Files of earlier runs\" on the Play page, or `cleanup-run`."
                })
                .push(findings);
        }
        // The files of a run whose game is still open belong there.
        None if cleaned_up || crate::planning::is_run_in_progress(game_root) => {}
        None =>
        {
            let prepared = read_capped(&journal, MAX_CONTROL_FILE_BYTES)
                .ok()
                .and_then(|text| {
                    text.lines().find_map(|line| {
                        line.strip_prefix("created_unix=")
                            .and_then(|value| value.trim().parse::<u64>().ok())
                    })
                })
                .map(|created| format!(" on {}", local_datetime(created)))
                .unwrap_or_default();
            FindingDraft::new(
                "run",
                "run.pending_cleanup",
                Severity::Info,
                "Files of a run are still in the game folder",
            )
            .detail(format!("They were put there for playing{prepared}, and it is not known whether the game was played."))
            .evidence(vec![journal_text.clone()])
            .fix("When you have finished playing, take them out: \"Files of earlier runs\" on the Play page, or `cleanup-run <journal>`.")
            .push(findings);
        }
    }
    return RunFindings { latest_journal: Some(journal_text), last_run: outcome };
}

/// The newest journal of a run. Manual edits (a ModLoader prune, a priority
/// apply) and other journaled changes write journals too; none of them is a
/// run to clean up, and taking one for the last run would hide the real one.
pub(super) fn latest_journal(directory: &Path) -> Option<PathBuf>
{
    let entries = fs::read_dir(directory).ok()?;
    return entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(OsStr::to_str) == Some("journal"))
        .filter(|path| crate::planning::is_run_journal(path))
        .max_by_key(|path| fs::metadata(path).and_then(|meta| meta.modified()).ok());
}

/// ModLoader caps its log at 5 MiB; read above that so the tail is never cut
/// simply because the file is larger than a control manifest.
pub(super) const MAX_LOG_TAIL_BYTES: u64 = 8 * 1024 * 1024;

pub(super) fn print_tail(path: &Path, label: &str, count: usize)
{
    // ModLoader writes folder names in the system code page, so a log that is
    // valid on disk can still fail a strict UTF-8 read.
    let Ok((text, _encoding)) = read_text_any_encoding_capped(path, MAX_LOG_TAIL_BYTES) else {
        println!("{label}: (missing or unreadable)");
        return;
    };
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    println!("--- {label} tail ---");
    for line in lines.iter().skip(start)
    {
        println!("{line}");
    }
}
