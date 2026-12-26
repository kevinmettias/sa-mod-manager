//! Which package's plugin executes a strategy.
//!
//! A strategy id means something only to the package that declares it and to
//! the packages that build on that one. Two games may use the same id for
//! different plugins, so a strategy is always looked up in the package that
//! selects it, resolved with its dependencies, and never across all packages.

use super::{
    ExternalPluginSpec, ExternalStrategySpec, LoadedPackage, PackageOutcome, PackageRecord,
    dependency_ids,
};
use crate::model::{StrategyConcern, StrategyId};
use crate::prelude::*;

impl LoadedPackage
{
    /// The plugin that executes the strategy `strategy_id` this package
    /// declares, or takes from a dependency, for `concern`. A built-in strategy
    /// has none.
    pub(crate) fn strategy_plugin(
        &self,
        concern: StrategyConcern,
        strategy_id: &StrategyId,
    ) -> Option<&ExternalPluginSpec>
    {
        let declared = self
            .strategies
            .as_ref()?
            .strategies
            .iter()
            .find(|strategy| return strategy.concern == concern && strategy.id == *strategy_id)?;
        return self
            .plugins
            .as_ref()?
            .plugins
            .iter()
            .find(|plugin| return plugin.id == declared.plugin);
    }
}

/// Put the plugin of a custom save strategy beside the save rules that name it.
/// Save rules travel without their package (a stored save policy, a scan of a
/// folder that is no game), and the strategy id alone would not say whose
/// plugin to ask.
pub(super) fn bind_save_strategy(resolved: &mut LoadedPackage)
{
    let named = resolved.saves.as_ref().and_then(|saves| {
        return match &saves.strategy
        {
            Some(crate::game::SaveStrategy::Custom(id)) => StrategyId::parse(id).ok(),
            _ => None,
        };
    });
    let plugin =
        named.and_then(|id| return resolved.strategy_plugin(StrategyConcern::Saves, &id).cloned());
    if let Some(saves) = &mut resolved.saves
    {
        saves.strategy_plugin = plugin;
    }
}

/// The strategies `package` takes from two packages that give one id different
/// plugins. Taking the first would run a plugin the author may not mean, so
/// the package has to declare the strategy itself.
pub(super) fn inherited_strategy_clashes(
    records: &BTreeMap<String, PackageRecord>,
    package: &LoadedPackage,
) -> Vec<String>
{
    let mut seen: BTreeMap<(StrategyConcern, StrategyId), (String, ExternalStrategySpec)> =
        BTreeMap::new();
    let mut reasons = Vec::new();
    for (owner, strategy) in inherited_strategies(records, package)
    {
        let key = (strategy.concern, strategy.id.clone());
        match seen.get(&key)
        {
            None =>
            {
                seen.insert(key, (owner, strategy));
            }
            Some((first, known)) if known.plugin != strategy.plugin => reasons.push(format!(
                "strategy `{}` for concern `{}` comes from both `{first}` and `{owner}` with different plugins; declare it in this package to choose one",
                strategy.id, strategy.concern
            )),
            Some(_) => {}
        }
    }
    return reasons;
}

/// The strategies `package` takes from other packages, each with the package
/// that declares it. A declaration hides the ones of the packages it builds on.
fn inherited_strategies(
    records: &BTreeMap<String, PackageRecord>,
    package: &LoadedPackage,
) -> Vec<(String, ExternalStrategySpec)>
{
    let mut found: Vec<(String, ExternalStrategySpec)> = Vec::new();
    let mut waiting = vec![(package, declared_keys(package))];
    while let Some((dependent, hidden)) = waiting.pop()
    {
        for id in dependency_ids(&dependent.depends)
        {
            let Some(PackageOutcome::Loaded(dependency)) =
                records.get(&id).map(|record| return &record.outcome)
            else
            {
                continue;
            };
            for strategy in dependency.strategies.iter().flat_map(|spec| return &spec.strategies)
            {
                let is_known = found
                    .iter()
                    .any(|(owner, known)| return *owner == id && known == strategy);
                if !is_known && !hidden.contains(&(strategy.concern, strategy.id.clone()))
                {
                    found.push((id.clone(), strategy.clone()));
                }
            }
            let below = hidden.union(&declared_keys(dependency)).cloned().collect();
            waiting.push((dependency, below));
        }
    }
    return found;
}

fn declared_keys(package: &LoadedPackage) -> BTreeSet<(StrategyConcern, StrategyId)>
{
    return package
        .strategies
        .iter()
        .flat_map(|spec| return &spec.strategies)
        .map(|strategy| return (strategy.concern, strategy.id.clone()))
        .collect();
}

#[cfg(test)]
mod tests;
