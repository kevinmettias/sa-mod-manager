//! `strategies.toml`: which strategy handles each concern of a game.

use super::{KnownFields, LoadedPackage, parse_known_fields, required_text};
use crate::prelude::*;

/// A strategy a package contributes to a policy concern (`deployment`,
/// `launch`, `conflicts` or `load-order`), executed by one of the package's
/// plugins through the concern's operation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExternalStrategySpec
{
    pub id: StrategyId,
    pub concern: StrategyConcern,
    pub plugin: CodecId,
}

/// Package-contributed strategies declared in `strategies.toml`.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct StrategiesSpec
{
    pub strategies: Vec<ExternalStrategySpec>,
}

pub(super) fn merge_strategies_dependencies(resolved: &mut LoadedPackage, dependencies: &[LoadedPackage])
{
    let declared = resolved.strategies.is_some();
    let mut spec = resolved.strategies.take().unwrap_or_default();
    let mut keys: BTreeSet<(StrategyConcern, StrategyId)> = spec
        .strategies
        .iter()
        .map(|item| (item.concern, item.id.clone()))
        .collect();
    for dependency in dependencies
    {
        let Some(strategies) = &dependency.strategies else
        {
            continue;
        };
        for strategy in &strategies.strategies
        {
            if keys.insert((strategy.concern, strategy.id.clone()))
            {
                spec.strategies.push(strategy.clone());
            }
        }
    }
    resolved.strategies = (declared || !spec.strategies.is_empty()).then_some(spec);
}

pub(super) fn missing_custom_strategy(
    resolved: &LoadedPackage,
    concern: StrategyConcern,
    section: &str,
    // strategy-text: allow: the policy parser already validated this id as a StrategyId before storing it in the typed strategy enum's Custom variant
    strategy_id: &str,
) -> Option<String>
{
    let declared = resolved.strategies.as_ref().is_some_and(|spec| {
        spec.strategies.iter().any(|strategy| {
            strategy.concern == concern && strategy.id.as_str() == strategy_id
        })
    });
    if declared
    {
        return None;
    }
    let mut known: Vec<&str> = match concern
    {
        StrategyConcern::Deployment => crate::strategies::DeploymentStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::Launch => crate::strategies::LaunchStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::Conflicts => crate::strategies::ConflictStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::LoadOrder => crate::strategies::LoadOrderStrategy::ALL
            .iter()
            .map(|strategy| strategy.policy_id())
            .collect(),
        StrategyConcern::Placement => crate::strategies::PlacementStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::Saves => crate::strategies::SaveStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
        StrategyConcern::Bootstrap => crate::strategies::BootstrapStrategy::ALL
            .iter()
            .map(|strategy| strategy.id())
            .collect(),
    };
    if let Some(spec) = &resolved.strategies
    {
        for strategy in &spec.strategies
        {
            if strategy.concern == concern
            {
                known.push(strategy.id.as_str());
            }
        }
    }
    return Some(format!(
        "`{section}` strategy `{strategy_id}` is not supported (known strategies: {})",
        known.join(", ")
    ));
}

/// A strategy id that may name either a built-in strategy or a validated open
/// id a package contributes in `strategies.toml`. The package loader later
/// rejects a custom id no resolved package declares for the concern, so the
/// parser keeps the value and load-time validation owns existence.
pub(super) fn parse_extensible_strategy<T: Clone>(
    table: &toml::Table,
    section: &str,
    builtin: &[T],
    id_of: fn(&T) -> &str,
    custom: fn(String) -> T,
) -> Result<Option<T>, String>
{
    let Some(value) = table.get("strategy") else
    {
        return Ok(None);
    };
    let Some(text) = value.as_str() else
    {
        return Err(format!("field `{section}.strategy` must be a string"));
    };
    let trimmed = text.trim();
    if let Some(strategy) = builtin.iter().find(|strategy| id_of(strategy) == trimmed)
    {
        return Ok(Some((*strategy).clone()));
    }
    let id = StrategyId::parse(trimmed)
        .map_err(|reason| format!("`{section}` strategy: {reason}"))?;
    return Ok(Some(custom(id.as_str().to_string())));
}

pub(super) fn required_extensible_strategy<T: Clone>(
    table: &toml::Table,
    section: &str,
    builtin: &[T],
    id_of: fn(&T) -> &str,
    custom: fn(String) -> T,
) -> Result<T, String>
{
    return parse_extensible_strategy(table, section, builtin, id_of, custom)?.ok_or_else(|| {
        format!("field `{section}.strategy` is required: name the strategy this policy executes")
    });
}

/// Every field this file may have.
const FIELDS: &KnownFields = &[
    ("", &["strategy"]),
    ("strategy", &["id", "concern", "plugin"]),
];

pub(super) fn parse_strategies_spec(path: &Path) -> Result<StrategiesSpec, String>
{
    let root = parse_known_fields(path, FIELDS)?;
    let Some(entries) = root.get("strategy").and_then(toml::Value::as_array) else
    {
        return Err(format!("{} must have [[strategy]] entries", path.display()));
    };
    let mut strategies = Vec::with_capacity(entries.len());
    let mut seen: BTreeSet<(StrategyConcern, StrategyId)> = BTreeSet::new();
    for entry in entries
    {
        let Some(table) = entry.as_table() else
        {
            return Err(format!("{} has a strategy that is not a table", path.display()));
        };
        let id = StrategyId::parse(required_text(table, "id")?)
            .map_err(|reason| format!("strategy {reason}"))?;
        let concern_text = required_text(table, "concern")?;
        let Some(concern) = StrategyConcern::from_id(concern_text.trim()) else
        {
            let known: Vec<&str> = StrategyConcern::ALL.iter().map(|item| item.id()).collect();
            return Err(format!(
                "strategy `{id}` concern `{concern_text}` is not supported (known concerns: {})",
                known.join(", ")
            ));
        };
        if !seen.insert((concern, id.clone()))
        {
            return Err(format!(
                "strategy `{id}` for concern `{concern}` is declared twice"
            ));
        }
        let plugin_text = required_text(table, "plugin")?;
        let plugin = CodecId::parse(plugin_text.trim())
            .map_err(|reason| format!("strategy `{id}` plugin: {reason}"))?;
        strategies.push(ExternalStrategySpec {
            id,
            concern,
            plugin,
        });
    }
    return Ok(StrategiesSpec { strategies });
}
