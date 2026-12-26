//! What the conflict report says about each merge: whether a deployment writes it, or why not.

use super::super::semantic_merge::{SemanticMerge, merging_plugins};
use super::super::{effective_rule_claim, pick_effective_winner};
use super::{MIN_COPIES_TO_MERGE, MergeDecision, MergeOutcome, decide_merges, protected_kind, protected_reason};
use crate::adapter_codecs::CodecSet;
use crate::game::GameContext;
use crate::prelude::{AppError, ContentEntry, Path, Serialize, WinnerClaims, winner_claims};

/// What becomes of one shared target when the profile is deployed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SemanticMergeState
{
    /// The merged bytes are deployed.
    Deployed,
    /// No plugin was asked.
    NotMerged,
    /// Every plugin declined, so load order decides as usual.
    Declined,
    /// The merge failed, and a deployment is refused until it is resolved.
    Refused,
}

/// The conflict report's line for one shared target.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SemanticMergeStatus
{
    pub(crate) target: String,
    pub(crate) providers: Vec<String>,
    /// The mod whose copy lands without a merge; empty when no copy does.
    pub(crate) winner: String,
    pub(crate) state: SemanticMergeState,
    /// Why the merge is not deployed, or what could still replace it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) reason: Option<String>,
    #[serde(flatten)]
    pub(crate) merge: Option<SemanticMergeProposal>,
}

/// The merged content a deployment writes, for machine readers.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct SemanticMergeProposal
{
    pub(crate) plugins: Vec<String>,
    pub(crate) merged_sha256: String,
    pub(crate) merged_bytes: usize,
    pub(crate) merged_hex: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) notes: Vec<String>,
}

impl From<SemanticMerge> for SemanticMergeProposal
{
    fn from(merge: SemanticMerge) -> Self
    {
        return Self {
            plugins: merge.plugins,
            merged_sha256: merge.sha256,
            merged_bytes: merge.content.len(),
            merged_hex: CodecSet::encode_plugin_hex(&merge.content),
            notes: merge.notes,
        };
    }
}

/// Say for every conflict whether a deployment merges it, or why not.
/// Byte-identical conflicts are left out: they hold nothing to merge.
pub(crate) fn semantic_merge_statuses(
    context: &GameContext,
    game_root: &Path,
    profile_name: &str,
    index: &[ContentEntry],
    winners: &WinnerClaims,
) -> Result<Vec<SemanticMergeStatus>, AppError>
{
    if merging_plugins(context).is_empty()
    {
        return Ok(Vec::new());
    }
    let mut decisions = decide_merges(context, game_root, profile_name)?;
    let mut statuses = Vec::new();
    for entry in index.iter().filter(|entry| return entry.providers.len() >= MIN_COPIES_TO_MERGE)
    {
        let status = match decisions.remove(&entry.target.to_lowercase())
        {
            Some(decision) => decided_status(&entry.target, decision),
            None => Some(undeployed_status(context, entry, winners)),
        };
        statuses.extend(status);
    }
    return Ok(statuses);
}

fn decided_status(target: &str, decision: MergeDecision) -> Option<SemanticMergeStatus>
{
    let (state, reason, merge) = match decision.outcome
    {
        MergeOutcome::Identical => return None,
        MergeOutcome::Declined => (
            SemanticMergeState::Declined,
            Some("no plugin merges it".to_string()),
            None,
        ),
        MergeOutcome::KeepWinner(reason) => (SemanticMergeState::NotMerged, Some(reason), None),
        MergeOutcome::Deploy(deployable) => (
            SemanticMergeState::Deployed,
            unread_copies_warning(&deployable.unlisted_mods),
            Some(deployable.merge.into()),
        ),
        MergeOutcome::Refuse(err) => (SemanticMergeState::Refused, Some(err.to_string()), None),
    };
    return Some(SemanticMergeStatus {
        target: target.to_string(),
        providers: decision.providers,
        winner: decision.winner,
        state,
        reason,
        merge,
    });
}

/// What could still keep a run from writing the merge: it never replaces a
/// copy the merge was not made from.
fn unread_copies_warning(unlisted_mods: &[String]) -> Option<String>
{
    if unlisted_mods.is_empty()
    {
        return None;
    }
    return Some(format!(
        "a later copy from {} would be kept instead; its files are only known once a run unpacks them",
        unlisted_mods.join(", ")
    ));
}

/// A conflict a run copies at most once: what left the other copies out.
fn undeployed_status(
    context: &GameContext,
    entry: &ContentEntry,
    winners: &WinnerClaims,
) -> SemanticMergeStatus
{
    let claims = winner_claims(winners, &entry.target);
    let winner = pick_effective_winner(&entry.providers, &claims).unwrap_or_default();
    let (state, reason) = match protected_kind(context, &entry.target)
    {
        // A deployment stops as well when nobody can say whether this is a save.
        Err(error) => (SemanticMergeState::Refused, error.to_string()),
        Ok(Some(kind)) => (SemanticMergeState::NotMerged, protected_reason(&kind)),
        Ok(None) if winner.is_empty() =>
        {
            (SemanticMergeState::NotMerged, "the profile's winner rules disagree, so no copy is deployed".to_string())
        }
        Ok(None) if effective_rule_claim(winners, entry).is_some() =>
        {
            (SemanticMergeState::NotMerged, format!("the profile stores `{winner}` as its winner"))
        }
        Ok(None) => (SemanticMergeState::NotMerged, "a deployment places at most one copy of it".to_string()),
    };
    return SemanticMergeStatus {
        target: entry.target.clone(),
        providers: entry.providers.clone(),
        winner,
        state,
        reason: Some(reason),
        merge: None,
    };
}
