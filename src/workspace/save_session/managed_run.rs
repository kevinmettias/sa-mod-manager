//! One managed run: begin a session, run the game, record its process and exit code, then end the session.

use super::super::transaction::process_start_ticks;
use super::{log_warn, AppError, SaveSessionEnd, Path, read_session, unix_now, write_session, BeginSaveSession, begin_save_session, end_save_session, LiveSaves};

/// The two results of a managed run, reported separately so a failed launch is
/// never confused with a failed save capture/restore.
#[derive(Debug)]
pub(crate) struct ManagedRunOutcome<RunOutput>
{
    pub(crate) run: Result<RunOutput, AppError>,
    pub(crate) ended: Result<SaveSessionEnd, AppError>,
}

/// Begin a session, run the game launcher, and finalize the session even when
/// the launch fails. This is the shared body of the CLI and UI managed paths.
/// Record the launched game process so recovery can refuse to touch saves while
/// the game is still running. Best-effort: a missing journal is already being
/// handled by the caller.
pub(crate) fn record_session_game_pid(
    game_root: &Path,
    session_id: &str,
    pid: u32,
) -> Result<(), AppError>
{
    let mut session = read_session(game_root, session_id)?;
    session.game.pid = Some(pid);
    session.game.pid_start = process_start_ticks(pid);
    session.game.program = crate::game_launch::program_image_name(pid);
    session.updated_unix = unix_now();
    write_session(game_root, &session)?;
    return Ok(());
}

/// Record the launched game's exit code on the session journal. This is
/// gameplay evidence: a clean exit (0) along with the captured save diff makes
/// a representative play checkable after the fact.
pub(crate) fn record_session_game_exit(
    game_root: &Path,
    session_id: &str,
    exit_code: Option<i64>,
)
{
    let Some(exit_code) = exit_code else {
        return;
    };
    let Ok(mut session) = read_session(game_root, session_id) else {
        return;
    };
    session.game.exit_code = Some(exit_code);
    session.updated_unix = unix_now();
    if let Err(err) = write_session(game_root, &session)
    {
        log_warn!("could not record the game exit code in the save session: {err}");
    }
}

pub(crate) fn run_managed_save_session<RunOutput>(
    request: BeginSaveSession<'_>,
    run: impl FnOnce(&str) -> Result<RunOutput, AppError>,
) -> Result<ManagedRunOutcome<RunOutput>, AppError>
{
    let game_root = request.game_root;
    let session = begin_save_session(request)?;
    // Started before the launch: how long it ran tells a game session from a
    // launcher that handed the game off and exited at once.
    let launched = std::time::Instant::now();
    let run_result = run(&session.session_id);
    // The process the launch waited on may have handed the game off (GTA V's
    // executable started directly, a game Steam restarts) and exited while
    // the game plays on. Ending now would capture, then put the player's own
    // saves back under a game that is still saving.
    if run_result.is_ok()
    {
        let program = read_session(game_root, &session.session_id)
            .ok()
            .and_then(|session| session.game.program);
        crate::game_launch::wait_for_handed_off_game(
            game_root,
            launched.elapsed(),
            program.as_deref(),
        );
    }
    // When the save folder held the set's line, the session's saves stay in
    // it, and the next session of the set needs to change nothing. Putting
    // the pre-session saves back undid the player's progress in the folder a
    // cloud-save client syncs, which then fought the manager on every launch.
    // A launch of another set swaps the line when it begins. Saves no set
    // owns are still put back.
    let ended = end_save_session(game_root, Some(&session.session_id), LiveSaves::Auto);
    return Ok(ManagedRunOutcome {
        run: run_result,
        ended,
    });
}
