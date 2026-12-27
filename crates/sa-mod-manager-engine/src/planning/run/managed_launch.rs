//! Launching the game for a managed run, waiting out a launcher hand-off, and recording and reporting how the launch and its cleanup went.

use super::{log_warn, GameLaunch, ExitStatus, AppError, Command, Path, PathBuf, game_executable_path_for_launch, Instant, unix_now, RUN_RESULT_SUCCESS, RUN_RESULT_GAME_ERROR, RUN_RESULT_LAUNCH_FAILED, RunOutcome, txid_from_journal, write_run_outcome, state_directory};

/// Milliseconds per second for a duration display.
pub(super) const MILLIS_PER_SECOND: u64 = 1000;

/// Whether a successful launch still needs the handed-off process watched.
pub(super) enum HandoffWait
{
    Wait,
    Skip,
}

pub(super) fn launch_game_and_wait_from_arguments(
    request: GameLaunch<'_>,
) -> Result<ExitStatus, AppError>
{
    let GameLaunch {
        game_root,
        variant,
        launcher,
        ..
    } = request;
    let resolved = crate::game_launch::resolve_game_launch(request)?;
    crate::game_launch::validate_launch(
        game_root,
        &resolved.executable,
        variant,
        launcher,
        &resolved.args,
    )?;
    let status = Command::new(&resolved.executable)
        .current_dir(game_root)
        .args(&resolved.args)
        .envs(&resolved.env)
        .status()?;
    return Ok(status);
}

pub(super) struct RunOutcomeContext<'a>
{
    pub(super) game_root: &'a Path,
    pub(super) journal_path: &'a Path,
    pub(super) profile_name: &'a str,
    pub(super) launch_args: &'a [String],
    pub(super) started_unix: u64,
}

pub(super) fn game_executable(
    game_root: &Path,
    variant: Option<&str>,
    launcher: Option<&str>,
) -> Result<PathBuf, AppError>
{
    return game_executable_path_for_launch(game_root, variant, launcher)?.ok_or_else(|| {
        AppError::Usage(format!(
            "game executable not found under {}",
            game_root.display()
        ))
    });
}

/// Wait for a handed-off game when the launch itself succeeded.
/// `program` is the file name of the program the launch started, when known.
pub(super) fn wait_for_handoff(wait: HandoffWait, game_root: &Path, launched: Instant, program: Option<&str>)
{
    if matches!(wait, HandoffWait::Wait)
    {
        crate::game_launch::wait_for_handed_off_game(game_root, launched.elapsed(), program);
    }
}

pub(super) fn record_run_outcome(
    context: RunOutcomeContext<'_>,
    status_result: &Result<ExitStatus, AppError>,
)
{
    let finished_unix = unix_now();
    let (result, exit_code) = match status_result {
        Ok(status) if status.success() => (RUN_RESULT_SUCCESS, status.code()),
        Ok(status) => (RUN_RESULT_GAME_ERROR, status.code()),
        Err(_) => (RUN_RESULT_LAUNCH_FAILED, None),
    };
    let outcome = RunOutcome {
        version: 1,
        txid: txid_from_journal(context.journal_path),
        profile: context.profile_name.to_string(),
        result: result.to_string(),
        exit_code,
        duration_ms: Some(
            finished_unix
                .saturating_sub(context.started_unix)
                .saturating_mul(MILLIS_PER_SECOND),
        ),
        launch_args: context.launch_args.to_vec(),
        started_unix: context.started_unix,
        finished_unix,
    };
    // Telemetry is best-effort: a failed write must not fail the run itself.
    if let Err(err) = write_run_outcome(&state_directory(context.game_root), &outcome)
    {
        log_warn!("could not record run outcome: {err}");
    }
}

/// Map a finished launch to the run's result. A non-zero game exit and a spawn
/// failure both surface as errors, matching the previous behavior.
pub(super) fn interpret_launch_status(status_result: Result<ExitStatus, AppError>) -> Result<(), AppError>
{
    return match status_result
    {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(AppError::Usage(format!(
            "game exited with status: {status}"
        ))),
        Err(err) => Err(err),
    };
}

/// A launched run reports both outcomes. A failed game and a failed cleanup
/// are independent, and the cleanup failure is the one that leaves the game
/// folder modded, so it is never hidden behind the game's own error; it names
/// the journal a later `cleanup-run` retries.
pub(super) fn finish_launched_run(
    launch: Result<(), AppError>,
    rollback: Result<(), AppError>,
    journal_path: &Path,
) -> Result<(), AppError>
{
    let Err(cleanup) = rollback else {
        return launch;
    };
    let failed_cleanup = format!(
        "cleanup of the run failed and the game folder still has its files; resolve the cause, then retry with `cleanup-run {}`",
        journal_path.display()
    );
    return Err(match launch
    {
        Ok(()) => cleanup.context(failed_cleanup),
        Err(game) => cleanup.context(format!("{game}; {failed_cleanup}")),
    });
}
