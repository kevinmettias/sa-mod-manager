//! The deployment order of a profile's enabled entries, by the game's load-order strategy.

use crate::adapter_codecs::CodecSet;
use crate::capabilities::PluginOperation;
use crate::capabilities::package_store::ExternalPluginSpec;
use crate::game::{GameContext, LoadOrderStrategy};
use crate::model::{StrategyConcern, StrategyId};
use crate::prelude::{AppError, BTreeMap, BTreeSet, Path, ProfileJson, ProfileModEntry};

/// Put the profile's enabled entries in deployment order: the user's order,
/// then a package strategy's permutation of it when the game selects one.
///
/// Every built-in strategy deploys the user's order. The numbers are written
/// by import (each new mod goes last) and by every reordering command, so
/// they always say something; sorting an `alphabetical` game by id instead
/// would change which file wins behind the user's back. Alphabetical is how
/// that game's loader starts plugins, and what decides entries whose numbers
/// are equal.
pub(super) fn order_entries(
    context: &GameContext,
    game_root: &Path,
    profile: &mut ProfileJson,
) -> Result<(), AppError>
{
    sort_by_user_order(&mut profile.mods);
    return match context.load_order_strategy()
    {
        LoadOrderStrategy::FolderPriority | LoadOrderStrategy::Alphabetical | LoadOrderStrategy::None => Ok(()),
        LoadOrderStrategy::Custom(strategy) => order_by_strategy(context, game_root, &strategy, profile),
    };
}

/// Ascending `load_order`, equal numbers by id.
fn sort_by_user_order(entries: &mut [ProfileModEntry])
{
    entries.sort_by(|left, right| {
        return left
            .load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id));
    });
}

/// Let the package's plugin order the entries.
fn order_by_strategy(
    context: &GameContext,
    game_root: &Path,
    strategy: &str,
    profile: &mut ProfileJson,
) -> Result<(), AppError>
{
    let strategy_id = StrategyId::parse(strategy)
        .map_err(|reason| AppError::Usage(format!("load-order strategy `{strategy}`: {reason}")))?;
    let plugin = context
        .strategy_plugin(StrategyConcern::LoadOrder, &strategy_id)
        .ok_or_else(|| {
            return AppError::Usage(format!(
                "load-order strategy `{strategy_id}` has no plugin declared for the load-order concern"
            ));
        })?;
    // The plugin answers with ids, so two entries sharing one cannot be told
    // apart.
    let mut ids = BTreeSet::new();
    for entry in &profile.mods
    {
        if !ids.insert(entry.id.as_str())
        {
            return Err(AppError::Usage(format!(
                "profile `{}` contains duplicate enabled mod id `{}`",
                profile.name, entry.id
            )));
        }
    }
    return order_with_plugin(plugin, game_root, &strategy_id, &mut profile.mods);
}

/// Reorder entries through a load-order plugin, which returns every entry id
/// exactly once. Missing, extra or duplicate ids are refused rather than
/// silently dropping or duplicating a mod.
pub(super) fn order_with_plugin(
    plugin: &ExternalPluginSpec,
    game_root: &Path,
    strategy_id: &StrategyId,
    enabled: &mut [ProfileModEntry],
) -> Result<(), AppError>
{
    if !plugin.declares_operation(PluginOperation::ResolveLoadOrder)
    {
        return Err(AppError::Usage(format!(
            "load-order strategy `{strategy_id}` plugin `{}` does not declare `resolve_load_order`",
            plugin.id
        )));
    }
    if enabled.is_empty()
    {
        return Ok(());
    }
    let entries: Vec<serde_json::Value> = enabled
        .iter()
        .map(|entry| {
            return serde_json::json!({
                "id": entry.id,
                "load_order": entry.load_order,
                "config": entry.config.display().to_string(),
            });
        })
        .collect();
    let response = CodecSet::invoke_plugin(
        plugin,
        game_root,
        PluginOperation::ResolveLoadOrder.id(),
        &serde_json::json!({
            "strategy": strategy_id.as_str(),
            "entries": entries,
        }),
    )
    .map_err(|err| return err.context(format!("load-order strategy `{strategy_id}`")))?;
    let Some(order) = response.get("order").and_then(serde_json::Value::as_array) else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` returned no load-order `order` list for strategy `{strategy_id}`",
            plugin.id
        )));
    };
    let mut positions: BTreeMap<&str, usize> = BTreeMap::new();
    for (position, item) in order.iter().enumerate()
    {
        let Some(id) = item.as_str() else
        {
            return Err(AppError::Usage(format!(
                "plugin `{}` load-order `order` must contain strings",
                plugin.id
            )));
        };
        positions.insert(id, position);
    }
    let is_exact_permutation = order.len() == enabled.len()
        && positions.len() == enabled.len()
        && enabled.iter().all(|entry| return positions.contains_key(entry.id.as_str()));
    if !is_exact_permutation
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` load-order `order` must be an exact permutation of the enabled mod ids",
            plugin.id
        )));
    }
    enabled.sort_by_key(|entry| {
        return positions.get(entry.id.as_str()).copied().unwrap_or(usize::MAX);
    });
    return Ok(());
}
