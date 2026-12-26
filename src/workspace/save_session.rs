use crate::prelude::*;

mod journal;
mod journal_store;
mod save_roots;
mod locks;
mod progress_diff;
mod outside_changes;
mod put_back;
mod folder_access;
mod preflight;
mod begin;
mod end;
mod recovery;
mod managed_run;

pub(crate) use self::journal::{SaveSession, SessionGame, SessionRevisions};
use self::journal::SessionState;
pub(crate) use self::journal_store::{active_session, list_sessions, read_session};
use self::journal_store::{new_session_id, session_directory, write_session};
pub(crate) use self::save_roots::SaveSessionRoot;
use self::save_roots::{manifests_for_session_roots, pre_root_directory, source_roots};
pub(crate) use self::locks::{SaveRootLocks, SaveSessionLock};
use self::locks::{gone_user, other_user, release_root_locks, root_lock_directory};
pub(crate) use self::progress_diff::SaveSessionDiff;
use self::progress_diff::captured_diff;
pub(crate) use self::outside_changes::{has_outside_progress, keep_play_before_moving};
pub(crate) use self::preflight::{SessionPreflight, preflight_save_session};
use self::preflight::profile_configuration_hash;
pub(crate) use self::begin::{BeginSaveSession, begin_save_session};
pub(crate) use self::end::{LiveSaves, SaveSessionEnd, end_save_session};
pub(crate) use self::recovery::{
    SaveSessionRecovery, recover_abandoned_sessions, recover_save_sessions,
};
use self::recovery::session_folders;
#[cfg(test)]
use self::recovery::is_session_abandoned;
pub(crate) use self::managed_run::{
    record_session_game_exit, record_session_game_pid, run_managed_save_session,
};

#[cfg(test)]
mod tests;
