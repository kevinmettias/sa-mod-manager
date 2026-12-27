//! What a package's conflict strategy decides about the targets several entries write.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::PluginOperation;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::game::GameContext;
use crate::model::{StrategyConcern, StrategyId};
use crate::prelude::{AppError, BTreeMap, BTreeSet, ContentIndex, Path};
use crate::workspace::{ProfileConflict, shared_target_conflicts};
use super::OrderedProfile;
use super::super::copy_journal::{WinnerClaims, destination_key};

/// One profile put to the conflict strategy of its game.
pub(super) struct ConflictQuestion<'a>
{
    pub(super) context: &'a GameContext,
    pub(super) game_root: &'a Path,
    pub(super) strategy: &'a str,
    pub(super) ordered: &'a OrderedProfile,
    /// The profile's content with its stored rules applied.
    pub(super) index: &'a ContentIndex,
    pub(super) rules: &'a WinnerClaims,
}

/// A conflict strategy's validated answer.
#[derive(Debug, Default)]
pub(super) struct ConflictDecisions
{
    /// Destination key → winning provider, for targets no stored rule decides.
    pub(super) winners: BTreeMap<String, String>,
    /// Target → whether its copies can be merged.
    pub(super) mergeable: BTreeMap<String, bool>,
}

/// Ask the package's plugin about every shared target.
pub(super) fn resolve_conflict_decisions(question: ConflictQuestion<'_>) -> Result<ConflictDecisions, AppError>
{
    let ConflictQuestion {
        context,
        game_root,
        strategy,
        ordered,
        index,
        rules,
    } = question;
    let strategy_id = StrategyId::parse(strategy)
        .map_err(|reason| return AppError::Usage(format!("conflict strategy `{strategy}`: {reason}")))?;
    let plugin = context
        .strategy_plugin(StrategyConcern::Conflicts, &strategy_id)
        .ok_or_else(|| {
            return AppError::Usage(format!(
                "conflict strategy `{strategy_id}` has no plugin declared for the conflicts concern"
            ));
        })?;
    // A shared file the plugin was never shown would go by load order, and
    // neither the user nor the plugin would know.
    let mut unlisted = ordered.unlisted_mods()?;
    unlisted.extend(index.not_indexed.iter().cloned());
    if !unlisted.is_empty()
    {
        return Err(AppError::Usage(format!(
            "conflict strategy `{strategy_id}` cannot decide this profile: the files of {} cannot be listed; import the package again so its files are extracted",
            unlisted.join(", ")
        )));
    }
    let conflicts = shared_target_conflicts(context, &index.entries, rules);
    return decide_with_plugin(plugin, game_root, &strategy_id, &conflicts);
}

/// Put the shared targets to a conflict plugin, which may answer
/// `{"decisions":[{"target":..., "winner":..., "mergeable":...}]}`. A target it
/// leaves out, or gives no winner, goes by load order. A winner it names for a
/// target the user's stored rules decide is not used.
pub(super) fn decide_with_plugin(
    plugin: &ExternalPluginSpec,
    game_root: &Path,
    strategy_id: &StrategyId,
    conflicts: &[ProfileConflict],
) -> Result<ConflictDecisions, AppError>
{
    if !plugin.declares_operation(PluginOperation::ResolveConflicts)
    {
        return Err(AppError::Usage(format!(
            "conflict strategy `{strategy_id}` plugin `{}` does not declare `resolve_conflicts`",
            plugin.id
        )));
    }
    if conflicts.is_empty()
    {
        return Ok(ConflictDecisions::default());
    }
    let conflicts_value = serde_json::to_value(conflicts)
        .map_err(|err| return AppError::Tool(format!("serialize conflicts for plugin `{}`: {err}", plugin.id)))?;
    let response = CodecSet::invoke_plugin(
        plugin,
        game_root,
        PluginOperation::ResolveConflicts.id(),
        &serde_json::json!({
            "strategy": strategy_id.as_str(),
            "conflicts": conflicts_value,
        }),
    )
    .map_err(|err| return err.context(format!("conflict strategy `{strategy_id}`")))?;
    let Some(answers) = response.get("decisions").and_then(serde_json::Value::as_array) else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` returned no conflict `decisions` list for strategy `{strategy_id}`",
            plugin.id
        )));
    };
    let by_target: BTreeMap<&str, &ProfileConflict> = conflicts
        .iter()
        .map(|conflict| return (conflict.target.as_str(), conflict))
        .collect();
    let mut answered = BTreeSet::new();
    let mut decisions = ConflictDecisions::default();
    for answer in answers
    {
        let decision = read_decision(plugin, answer, &by_target)?;
        let target = decision.conflict.target.as_str();
        if !answered.insert(target)
        {
            return Err(AppError::Usage(format!(
                "plugin `{}` decided conflict target `{target}` more than once",
                plugin.id
            )));
        }
        if let Some(mergeable) = decision.mergeable
        {
            decisions.mergeable.insert(target.to_string(), mergeable);
        }
        // A stored rule is the user's own choice; the plugin decides only
        // what no rule does.
        if let Some(winner) = decision.winner
            && decision.conflict.winner_override.is_none()
        {
            decisions.winners.insert(destination_key(target), winner.to_string());
        }
    }
    return Ok(decisions);
}

/// One answer, checked against the target it is about.
struct ConflictDecision<'a>
{
    conflict: &'a ProfileConflict,
    winner: Option<&'a str>,
    mergeable: Option<bool>,
}

fn read_decision<'a>(
    plugin: &ExternalPluginSpec,
    answer: &'a serde_json::Value,
    by_target: &BTreeMap<&str, &'a ProfileConflict>,
) -> Result<ConflictDecision<'a>, AppError>
{
    let Some(object) = answer.as_object() else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` conflict decision must be an object",
            plugin.id
        )));
    };
    let Some(target) = object.get("target").and_then(serde_json::Value::as_str) else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` conflict decision is missing `target`",
            plugin.id
        )));
    };
    let Some(conflict) = by_target.get(target).copied() else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` resolved unknown conflict target `{target}`",
            plugin.id
        )));
    };
    let mergeable = match object.get("mergeable")
    {
        None => None,
        Some(value) => Some(value.as_bool().ok_or_else(|| {
            return AppError::Usage(format!(
                "plugin `{}` conflict decision `mergeable` for `{target}` must be a boolean",
                plugin.id
            ));
        })?),
    };
    let winner = match object.get("winner")
    {
        None => None,
        Some(value) => Some(value.as_str().ok_or_else(|| {
            return AppError::Usage(format!(
                "plugin `{}` conflict decision `winner` for `{target}` must be a string",
                plugin.id
            ));
        })?),
    };
    if let Some(winner) = winner
        && !conflict.providers.iter().any(|provider| return provider == winner)
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` chose winner `{winner}` for `{target}`, which is not one of its providers",
            plugin.id
        )));
    }
    return Ok(ConflictDecision {
        conflict,
        winner,
        mergeable,
    });
}
