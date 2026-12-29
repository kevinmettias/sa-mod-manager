//! The sessions that did not end yet: one that is played at this moment, and one
//! that was cut off, which the next launch brings to its end.

use super::{AppError, Path, SaveSession, SaveSessionRecovery, SessionState, list_sessions};
use super::recovery::{is_session_abandoned, recover_abandoned_session};
use crate::game_launch::running_install_programs;
use crate::planning::{acquire_run_lock, is_run_in_progress};

impl SaveSession
{
    fn is_unended(&self) -> bool
    {
        return !self.is_finalized() && !self.waiting;
    }

    /// Its game, or the launch that began it, still runs.
    #[must_use]
    pub fn is_in_play(&self) -> bool
    {
        return self.is_unended() && !is_session_abandoned(self);
    }
}

/// The session that plays this set and did not end yet, played on or cut off, once its
/// saves are in the folder of the game: what was saved in it is in that folder alone.
pub(crate) fn unended_session_of(game_root: &Path, set: &str) -> Option<SaveSession>
{
    let has_its_saves = |session: &SaveSession| return session.session_state() == Some(SessionState::Materialized);
    return list_sessions(game_root).into_iter().find(|session| return session.save_set == set && session.is_unended() && has_its_saves(session));
}

/// The session whose game, or the launch that began it, still runs.
pub fn session_in_play(game_root: &Path) -> Option<SaveSession>
{
    return list_sessions(game_root).into_iter().find(SaveSession::is_in_play);
}

/// What became of a play that was cut off.
#[derive(Clone, Debug)]
pub enum CutOffPlay
{
    /// There is none.
    None,
    /// There is one, and something of the game or of a launch still runs.
    StillBusy,
    /// It was brought to its end, or the report says why that has to wait.
    Ended { profile: String, report: SaveSessionRecovery },
}

/// Bring a play that was cut off to its end, as the next launch would: what was played is
/// kept in the save set, and the saves are put in order. A session that was begun by hand
/// has no game of its own, so whoever began it ends it.
pub fn finish_cut_off_play(game_root: &Path) -> Result<CutOffPlay, AppError>
{
    let Some(session) = cut_off_session(game_root).filter(|session| return session.game.pid.is_some()) else
    {
        return Ok(CutOffPlay::None);
    };
    // The game can have gone on in another process than the one it was started as.
    if !running_install_programs(game_root).is_empty() || is_run_in_progress(game_root)
    {
        return Ok(CutOffPlay::StillBusy);
    }
    // No launch may begin meanwhile.
    let Ok(_lock) = acquire_run_lock(game_root) else
    {
        return Ok(CutOffPlay::StillBusy);
    };
    let profile = session.profile.clone();
    return Ok(CutOffPlay::Ended { profile, report: recover_abandoned_session(game_root, session)? });
}

/// The newest session that neither its game nor its launch can end any more.
pub fn cut_off_session(game_root: &Path) -> Option<SaveSession>
{
    return list_sessions(game_root).into_iter().find(|session| return session.is_unended() && is_session_abandoned(session));
}
