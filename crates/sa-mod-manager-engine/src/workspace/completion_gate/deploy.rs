//! The deploy gate item: whether a recorded deploy and restore still validates the current profile revision.

use crate::prelude::{
    DeployEvidence, Path, latest_deploy_evidence,
    profile_manifest_hash, read_deploy_history, read_run_outcome_for_journal,
    state_directory,
};
use super::{GateStatus, GateItem};

/// How many leading characters a collision sample shows.
pub(super) const EVIDENCE_TEXT_CHARS: usize = 12;

pub(super) struct DeployItemStatus
{
    pub(super) status: GateStatus,
    pub(super) detail: String,
    pub(super) evidence: Vec<String>,
}

pub(super) fn collect_deploy_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let journals = retained_journals(game_root);
    let history = read_deploy_history(game_root);
    let evidence = latest_deploy_evidence(&history, profile_name);
    let recorded_journal = evidence
        .as_ref()
        .map(|evidence| evidence.journal.clone());
    // The revision the deploy is compared with: everything a run reads when
    // the record has it, else (an older record) the profile manifest hash.
    let current_hash = match evidence.as_ref().and_then(|evidence| evidence.inputs_revision.as_ref())
    {
        // A revision recorded before launch settings were left out of it
        // still counts while it holds.
        Some(recorded) => Some(recorded.clone())
            .filter(|recorded| crate::workspace::is_profile_inputs_revision_current(game_root, profile_name, recorded))
            .or_else(|| crate::workspace::profile_inputs_revision(game_root, profile_name).ok()),
        // A hash recorded in the earlier form still counts while it holds.
        None => evidence
            .as_ref()
            .and_then(|evidence| evidence.manifest_hash.clone())
            .filter(|recorded| crate::workspace::is_profile_manifest_current(game_root, profile_name, recorded))
            .or_else(|| profile_manifest_hash(game_root, profile_name).ok()),
    };
    let last_run = evidence
        .as_ref()
        .and_then(|evidence| {
            read_run_outcome_for_journal(
                &state_directory(game_root),
                Path::new(&evidence.journal),
            )
        })
        .map(|run| run.result)
        .unwrap_or_else(|| "none recorded".to_string());
    let deploy_status = match evidence
    {
        Some(evidence) if evidence.rolled_back =>
            rolled_back_deploy_item(&evidence, current_hash.as_deref(), &last_run, journals),
        Some(evidence) =>
        {
            let name = journal_name(&evidence.journal);
            DeployItemStatus {
                status: GateStatus::Attention,
                detail: format!(
                    "deployment {name} is still materialized; last run: {last_run}; {journals} retained journal(s)"
                ),
                evidence: vec![evidence.journal],
            }
        }
        None =>
        {
            DeployItemStatus {
                status: GateStatus::Unknown,
                detail: format!(
                    "no deploy/restore history yet; last run: {last_run}; {journals} retained journal(s)"
                ),
                evidence: Vec::new(),
            }
        }
    };
    let status = deploy_status.status;
    let detail = deploy_status.detail;
    let evidence_list = deploy_status.evidence;
    // History outlives the journal it names (GC prunes old runs), so say when
    // the referenced journal is gone instead of printing a path that looks
    // actionable. The evidence still comes from the deploy history and keeps
    // its status.
    let retained = recorded_journal
        .as_deref()
        .is_some_and(|journal| is_journal_retained(game_root, journal));
    let (detail, evidence_list) = if recorded_journal.is_some() && !retained
    {
        (
            format!("{detail}; the recorded journal has since been pruned"),
            evidence_list
                .into_iter()
                .map(|path| format!("{path} (since pruned; the deploy history still records it)"))
                .collect(),
        )
    }
    else
    {
        (detail, evidence_list)
    };
    items.push(GateItem {
        id: "deploy".to_string(),
        title: "A run went into the game and out again".to_string(),
        status,
        detail,
        evidence: evidence_list,
    });
}

/// A deploy that was rolled back is good evidence only for the profile revision
/// that was deployed: a profile edited since is not validated by it.
pub(super) fn rolled_back_deploy_item(
    evidence: &DeployEvidence,
    current_hash: Option<&str>,
    last_run: &str,
    journals: usize,
) -> DeployItemStatus
{
    let name = journal_name(&evidence.journal);
    let recorded = evidence
        .inputs_revision
        .as_deref()
        .or(evidence.manifest_hash.as_deref());
    let stale = matches!(
        (recorded, current_hash),
        (Some(old), Some(new)) if old != new
    );
    let status = if stale
    {
        GateStatus::Attention
    }
    else
    {
        GateStatus::Ok
    };
    let note = if stale
    {
        format!(
            ", but the profile changed since (deploy revision {} → {}); re-run prepare-run for the current profile",
            short_revision(recorded.unwrap_or("")),
            short_revision(current_hash.unwrap_or("")),
        )
    }
    else if recorded.is_some()
    {
        " (current profile revision)".to_string()
    }
    else
    {
        " (profile revision not recorded)".to_string()
    };
    return DeployItemStatus {
        status,
        detail: format!(
            "deploy and restore recorded for {name}{note}; last run: {last_run}; {journals} retained journal(s)"
        ),
        evidence: vec![evidence.journal.clone()],
    };
}

pub(super) fn is_journal_retained(game_root: &Path, journal: &str) -> bool
{
    let path = Path::new(journal);
    if path.is_absolute()
    {
        return path.is_file();
    }
    return game_root.join(path).is_file();
}

pub(super) fn journal_name(journal: &str) -> &str
{
    return journal.rsplit('/').next().unwrap_or(journal);
}

pub(super) fn short_revision(hash: &str) -> &str
{
    let text = hash.strip_prefix("sha256:").unwrap_or(hash);
    return &text[..text.len().min(EVIDENCE_TEXT_CHARS)];
}

pub(super) fn retained_journals(game_root: &Path) -> usize
{
    let Ok(entries) = std::fs::read_dir(state_directory(game_root).join("journals")) else
    {
        return 0;
    };
    return entries
        .flatten()
        .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("journal"))
        .count();
}
