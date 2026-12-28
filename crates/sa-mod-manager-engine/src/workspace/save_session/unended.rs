//! The sessions that did not end yet: one that is played at this moment, and one
//! that was cut off, which the next launch brings to its end.

use super::{Path, SaveSession, list_sessions};
use super::recovery::is_session_abandoned;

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

/// The session whose game, or the launch that began it, still runs.
pub fn session_in_play(game_root: &Path) -> Option<SaveSession>
{
    return list_sessions(game_root).into_iter().find(SaveSession::is_in_play);
}

/// The newest session that neither its game nor its launch can end any more.
pub fn cut_off_session(game_root: &Path) -> Option<SaveSession>
{
    return list_sessions(game_root).into_iter().find(|session| return session.is_unended() && is_session_abandoned(session));
}
