/// Fixture values: the deploy history under judgment is what these name.
#[cfg(test)]
const FIRST_STAMP: u64 = 2;
#[cfg(test)]
const SECOND_STAMP: u64 = 3;
use crate::prelude::{
    AppError, Deserialize, Path, PathBuf, Serialize, fs, state_directory, unix_now,
    write_text_atomic,
};

/// One deploy/restore event. This is provenance, not transaction state: the
/// journal remains authoritative for rollback, and a missing history file never
/// blocks an operation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct DeployEvent
{
    /// `prepared` or `rolled-back`.
    pub(crate) kind: String,
    /// Profile name for a prepare; empty for a rollback (the journal owns it).
    pub(crate) profile: String,
    /// Case-folded journal path; the pairing identity for prepare/rollback.
    pub(crate) journal: String,
    /// The profile's manifest hash at prepare time, so evidence can be tied to
    /// the exact revision that was deployed. Absent on older records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) manifest_hash: Option<String>,
    /// `profile_inputs_revision` at prepare time: every profile, mod config
    /// and ModLoader priority edit a run honours changes it. Absent on older
    /// records, which are judged by `manifest_hash`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) inputs_revision: Option<String>,
    pub(crate) unix: u64,
}

const DEPLOY_HISTORY_VERSION: usize = 500;

/// Normalize the journal identity so a forward-slash invocation and a
/// backslash invocation pair as one transaction.
pub(crate) fn journal_identity(journal: &Path) -> String
{
    return journal
        .display()
        .to_string()
        .replace('\\', "/")
        .to_ascii_lowercase();
}

/// Append one event, compacting the file when it grows past the retention cap.
pub(crate) fn record_deploy_event(
    game_root: &Path,
    kind: &str,
    profile: &str,
    journal: &Path,
) -> Result<(), AppError>
{
    let path = history_path(game_root);
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let prepared = kind == "prepared" && !profile.is_empty();
    let manifest_hash = prepared
        .then(|| crate::workspace::profile_manifest_hash(game_root, profile).ok())
        .flatten();
    let inputs_revision = prepared
        .then(|| crate::workspace::profile_inputs_revision(game_root, profile).ok())
        .flatten();
    let mut lines = read_lines(&path);
    lines.push(serde_json::to_string(&DeployEvent {
        kind: kind.to_string(),
        profile: profile.to_string(),
        journal: journal_identity(journal),
        manifest_hash,
        inputs_revision,
        unix: unix_now(),
    })
    .map_err(|err| AppError::Tool(format!("serialize deploy event: {err}")))?);
    let keep_from = lines.len().saturating_sub(DEPLOY_HISTORY_VERSION);
    lines.drain(..keep_from);
    let mut text = lines.join("\n");
    text.push('\n');
    return write_text_atomic(&path, &text);
}

/// Read the recorded events; malformed lines are skipped rather than failing a
/// diagnostic report.
pub(crate) fn read_deploy_history(game_root: &Path) -> Vec<DeployEvent>
{
    return read_lines(&history_path(game_root))
        .iter()
        .filter_map(|line| serde_json::from_str::<DeployEvent>(line).ok())
        .collect();
}

pub(crate) fn latest_deploy_evidence(
    history: &[DeployEvent],
    profile: &str,
) -> Option<DeployEvidence>
{
    let prepared = history
        .iter()
        .rev()
        .find(|event| event.kind == "prepared" && event.profile == profile)?;
    let rolled_back = history.iter().any(|event| {
        event.kind == "rolled-back"
            && event.journal == prepared.journal
            && event.unix >= prepared.unix
    });
    return Some(DeployEvidence {
        journal: prepared.journal.clone(),
        manifest_hash: prepared.manifest_hash.clone(),
        inputs_revision: prepared.inputs_revision.clone(),
        rolled_back,
    });
}

fn history_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root)
        .join("deploy-history.jsonl");
}

/// The most recent prepared event for `profile` and whether its journal was
/// rolled back. Evidence is profile-scoped: another profile's deploy must not
/// make this one look validated.
pub(crate) struct DeployEvidence
{
    pub(crate) journal: String,
    /// The profile revision recorded with the prepare, when the record has one.
    pub(crate) manifest_hash: Option<String>,
    /// The fuller revision of everything the run read, when recorded.
    pub(crate) inputs_revision: Option<String>,
    pub(crate) rolled_back: bool,
}

fn read_lines(path: &Path) -> Vec<String>
{
    let Ok(text) = fs::read_to_string(path) else
    {
        return Vec::new();
    };
    return text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_string)
        .collect();
}

#[cfg(test)]
mod tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use std::env;

    #[test]
    fn deploy_events_pair_prepare_with_its_rollback()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-deploy-history-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&root).fixture("create fixture");
        assert!(read_deploy_history(&root).is_empty());
        assert!(latest_deploy_evidence(&read_deploy_history(&root), "p").is_none());

        record_deploy_event(&root, "prepared", "p", Path::new("C:\\State\\A.JOURNAL"))
            .fixture("record prepared");
        let history = read_deploy_history(&root);
        let evidence = latest_deploy_evidence(&history, "p").fixture("evidence");
        assert!(!evidence.rolled_back);
        assert_eq!(evidence.journal, "c:/state/a.journal");

        record_deploy_event(&root, "rolled-back", "", Path::new("C:/State/a.journal"))
            .fixture("record rollback");
        let evidence = latest_deploy_evidence(&read_deploy_history(&root), "p")
            .fixture("evidence");
        assert!(
            evidence.rolled_back,
            "a slash-variant journal path pairs with the prepared event"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn deploy_evidence_is_scoped_to_the_profile()
    {
        let history = vec![
            DeployEvent {
                kind: "prepared".to_string(),
                profile: "a".to_string(),
                journal: "j/a".to_string(),
                manifest_hash: Some("sha256:aaa".to_string()),
                inputs_revision: None,
                unix: 1,
            },
            DeployEvent {
                kind: "prepared".to_string(),
                profile: "b".to_string(),
                journal: "j/b".to_string(),
                manifest_hash: Some("sha256:bbb".to_string()),
                inputs_revision: None,
                unix: FIRST_STAMP,
            },
            DeployEvent {
                kind: "rolled-back".to_string(),
                profile: String::new(),
                journal: "j/b".to_string(),
                manifest_hash: None,
                inputs_revision: None,
                unix: SECOND_STAMP,
            },
        ];
        let a = latest_deploy_evidence(&history, "a").fixture("a evidence");
        assert_eq!(a.journal, "j/a");
        assert_eq!(a.manifest_hash.as_deref(), Some("sha256:aaa"));
        assert!(!a.rolled_back, "b's rollback does not apply to a");
        let b = latest_deploy_evidence(&history, "b").fixture("b evidence");
        assert!(b.rolled_back);
        assert!(latest_deploy_evidence(&history, "c").is_none());
    }
}
