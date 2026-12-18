//! The last run: its journal findings and the `last-run` printout with log tails.

use super::{Path, AppError, collect_doctor_report, human_datetime, is_environment_session_newer, RUN_RESULT_SUCCESS, PathBuf, OsStr, fs, RunOutcome, Finding, state_directory, interrupted_install, FindingDraft, Severity, read_run_outcome_for_journal, read_capped, MAX_CONTROL_FILE_BYTES, RUN_RESULT_LAUNCH_FAILED, read_text_any_encoding_capped};

/// `print_tail` shows this many trailing log lines.
pub(super) const LOG_TAIL_LINES: usize = 30;

/// Print the last run with the two log tails, without requiring the full doctor.
pub(crate) fn print_last_run(game_root: &Path) -> Result<(), AppError>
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
    let log_files: Vec<(String, usize)> = match context.runtime_logs()
    {
        Some(specs) => specs
            .into_iter()
            .map(|log| (log.path, log.lines))
            .collect(),
        None => context
            .install
            .as_ref()
            .map(|install| {
                install
                    .adapter
                    .runtime_log_files()
                    .iter()
                    .map(|log| (log.path.to_string(), log.lines))
                    .collect()
            })
            .unwrap_or_default(),
    };
    for (log_path, lines) in log_files
    {
        let path = runtime_root.join(&log_path);
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or(&log_path);
        print_tail(&path, name, lines);
    }
    for name in ["CrashInfo.log", "crashinfo.log"]
    {
        let path = runtime_root.join(name);
        if path.is_file()
        {
            print_tail(&path, name, LOG_TAIL_LINES);
            break;
        }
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
            "An install was interrupted",
        )
        .detail(format!("Transaction {} left an install lock.", lock.txid))
        .evidence(vec![lock.journal.display().to_string()])
        .fix("Run `recover` to roll it back.")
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
                "Last run exited successfully",
            )
            .detail(format!("{} ({} ms)", outcome.txid, outcome.duration_ms.unwrap_or(0)))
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
            FindingDraft::new("run", "run.last_failed", severity, "Last run failed")
                .detail(format!(
                    "{} result={} exit={:?}",
                    outcome.txid, outcome.result, outcome.exit_code
                ))
                .evidence(vec![journal_text.clone()])
                .fix(if cleaned_up
                {
                    "Run `last-run` for log tails; the run is already cleaned up."
                }
                else
                {
                    "Run `last-run` for log tails, then `cleanup-run` to restore the pre-run state."
                })
                .push(findings);
        }
        None if cleaned_up => {}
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
                .map(|created| format!(" (prepared {})", human_datetime(created)))
                .unwrap_or_default();
            FindingDraft::new(
                "run",
                "run.pending_cleanup",
                Severity::Info,
                "A materialized run is pending cleanup",
            )
            .detail(format!(
                "The journal has no recorded launch outcome{prepared}."
            ))
            .evidence(vec![journal_text.clone()])
            .fix("Clean up with `cleanup-run <journal>` when finished playing.")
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
