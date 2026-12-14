//! The observed execution of an experiment: the latest managed save session for the profile and its result.

use super::{Serialize, Deserialize, Path, list_sessions};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct ExperimentResult
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) revision: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) changed: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) added: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) removed: Option<usize>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentSession
{
    pub(crate) session_id: String,
    pub(crate) state: String,
    pub(crate) backend: String,
    pub(crate) save_set: String,
    pub(crate) revision: String,
    pub(crate) started_unix: u64,
    pub(crate) updated_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) game_exit_code: Option<i64>,
    #[serde(flatten)]
    pub(crate) result: ExperimentResult,
}

/// The observed execution of the environment: a managed save session, not the
/// environment specification that was requested.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct ExperimentExecution
{
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) session: Option<ExperimentSession>,
}

pub(super) fn collect_experiment_execution(
    game_root: &Path,
    profile_name: &str,
) -> Option<ExperimentExecution>
{
    let session = list_sessions(game_root)
        .into_iter()
        .filter(|session| session.profile == profile_name)
        .max_by_key(|session| session.updated_unix)?;
    return Some(ExperimentExecution {
        session: Some(ExperimentSession {
            session_id: session.session_id,
            state: session.state,
            backend: session.backend,
            save_set: session.save_set,
            revision: session.revision,
            started_unix: session.started_unix,
            updated_unix: session.updated_unix,
            game_pid: session.game.pid,
            game_exit_code: session.game.exit_code,
            result: ExperimentResult {
                revision: session.revisions.result,
                changed: session.result_diff.as_ref().map(|diff| diff.changed),
                added: session.result_diff.as_ref().map(|diff| diff.added),
                removed: session.result_diff.as_ref().map(|diff| diff.removed),
            },
        }),
    });
}
