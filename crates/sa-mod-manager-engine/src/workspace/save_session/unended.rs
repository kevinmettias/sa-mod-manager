//! The sessions that did not end yet: one that is played at this moment, and one
//! that was cut off, which the next launch brings to its end.

use super::{Path, SaveSession, list_sessions};
use super::recovery::is_session_abandoned;

fn newest_unended(game_root: &Path, is_cut_off: bool) -> Option<SaveSession>
{
    let is_unended = |session: &SaveSession| return !session.is_finalized() && !session.waiting;
    return list_sessions(game_root).into_iter().find(|session| return is_unended(session) && is_session_abandoned(session) == is_cut_off);
}

/// The session whose game, or the launch that began it, still runs.
pub fn session_in_play(game_root: &Path) -> Option<SaveSession>
{
    return newest_unended(game_root, false);
}

/// The newest session that neither its game nor its launch can end any more.
pub fn cut_off_session(game_root: &Path) -> Option<SaveSession>
{
    return newest_unended(game_root, true);
}
