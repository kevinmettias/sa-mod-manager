//! Gathers a profile's enabled mods and every constraint source, runs the solver, and stamps each report's status.

use crate::model::{StrategyConcern, StrategyId};
use crate::planning::{LoadOrderConstraint, solve_load_order};
use super::{ProfileOrderRule, ConstraintReport, Path, LoadOrderReport, AppError, ProfileModEntry, state_directory, read_profile_json, solve_matchable_mods, add_mod_config_constraints, ModConfigSources, ConstraintSink, add_catalog_constraints, LOAD_ORDER_STATUS_IN_CYCLE, LOAD_ORDER_STATUS_BLOCKED, LOAD_ORDER_STATUS_APPLIED, LOAD_ORDER_STATUS_SAME_MOD, BTreeMap, OrderedMod};

/// What a caller adds to a profile's stored ordering inputs: profile rules
/// in place of the stored ones, and constraints with their reports.
pub(super) struct ExtraOrderInputs<'a>
{
    pub(super) rules: Option<&'a [ProfileOrderRule]>,
    pub(super) constraints: &'a [LoadOrderConstraint],
    pub(super) reports: Vec<ConstraintReport>,
}

pub(super) fn plan_load_order_under(
    game_root: &Path,
    profile_name: &str,
    extra: ExtraOrderInputs<'_>,
) -> Result<LoadOrderReport, AppError>
{
    let ExtraOrderInputs { rules, constraints: extra_constraints, reports: extra_reports } = extra;
    let enabled = enabled_entries(game_root, profile_name)?;
    let ordered_ids: Vec<String> = enabled.iter().map(|entry| entry.id.clone()).collect();
    let references: Vec<&ProfileModEntry> = enabled.iter().collect();
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let mut profile_rules = read_profile_json(&profile_path)?;
    if let Some(rules) = rules
    {
        profile_rules.load_order_rules = rules.to_vec();
    }
    let matchable = solve_matchable_mods(game_root, &profile_rules, &references);
    let mut constraints: Vec<LoadOrderConstraint> = Vec::new();
    let mut reports: Vec<ConstraintReport> = Vec::new();

    add_mod_config_constraints(
        game_root,
        ModConfigSources {
            enabled: &references,
            matchable: &matchable,
        },
        ConstraintSink {
            constraints: &mut constraints,
            reports: &mut reports,
        },
    );
    add_catalog_constraints(game_root, &matchable, &mut constraints, &mut reports);
    super::super::profile_rules::add_profile_rule_constraints(
        &profile_rules.load_order_rules,
        &matchable,
        &mut constraints,
        &mut reports,
    );
    constraints.extend(extra_constraints.iter().cloned());
    reports.extend(extra_reports);

    let solution = solve_load_order(&ordered_ids, &constraints);
    for report in &mut reports
    {
        if !report.status.is_empty()
        {
            continue;
        }
        let cyclic_edge = solution.cycle.iter().any(|id| id == &report.before)
            || solution.cycle.iter().any(|id| id == &report.after);
        let blocked_edge = solution.blocked.iter().any(|id| id == &report.before)
            || solution.blocked.iter().any(|id| id == &report.after);
        report.status = if cyclic_edge
        {
            LOAD_ORDER_STATUS_IN_CYCLE
        }
        else if blocked_edge
        {
            LOAD_ORDER_STATUS_BLOCKED
        }
        else if solution.applied.iter().any(|id| id == &report.id)
        {
            LOAD_ORDER_STATUS_APPLIED
        }
        else
        {
            LOAD_ORDER_STATUS_SAME_MOD
        }
        .to_string();
    }

    let current_position: BTreeMap<&str, usize> = enabled
        .iter()
        .enumerate()
        .map(|(index, entry)| (entry.id.as_str(), index))
        .collect();
    let mut order = Vec::with_capacity(solution.order.len());
    for (suggested, id) in solution.order.iter().enumerate()
    {
        let current_order = current_position
            .get(id.as_str())
            .map(|position| *position as i32)
            .unwrap_or(-1);
        order.push(OrderedMod {
            id: id.clone(),
            current_order,
            suggested_order: suggested as i32,
        });
    }
    return Ok(LoadOrderReport {
        profile: profile_name.to_string(),
        order,
        constraints: reports,
        cycle: solution.cycle,
    });
}

pub(super) fn enabled_entries(game_root: &Path, profile_name: &str) -> Result<Vec<ProfileModEntry>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let mut enabled: Vec<ProfileModEntry> =
        profile.mods.into_iter().filter(|entry| entry.enabled).collect();
    let context = crate::game::GameContext::resolve(game_root);
    let strategy = context.load_order_strategy();
    if let crate::game::LoadOrderStrategy::Custom(strategy_text) = &strategy
    {
        let strategy_id = StrategyId::parse(strategy_text).map_err(|reason| {
            AppError::Usage(format!("load-order strategy `{strategy_text}`: {reason}"))
        })?;
        apply_custom_load_order(&context, game_root, &strategy_id, &mut enabled)?;
    }
    else
    {
        sort_enabled_entries(&mut enabled, strategy);
    }
    return Ok(enabled);
}

/// Order enabled profile entries by the resolved load-order strategy.
fn sort_enabled_entries(
    enabled: &mut [ProfileModEntry],
    strategy: crate::game::LoadOrderStrategy,
)
{
    use crate::game::LoadOrderStrategy;
    match strategy
    {
        LoadOrderStrategy::AsiAlpha => enabled.sort_by(|left, right| left.id.cmp(&right.id)),
        // No game-specific policy still uses the manager's generic profile
        // ordering (numeric load order, then id).
        LoadOrderStrategy::ModLoaderPriority
        | LoadOrderStrategy::None
        | LoadOrderStrategy::Custom(_) => enabled.sort_by(|left, right| {
            left.load_order
                .cmp(&right.load_order)
                .then_with(|| left.id.cmp(&right.id))
        }),
    }
}

/// Reorder enabled entries through a package-contributed load-order plugin.
/// The plugin receives the entries and returns an exact permutation of their
/// ids; the host rejects missing, extra or duplicate ids rather than silently
/// dropping or duplicating a mod.
fn apply_custom_load_order(
    context: &crate::game::GameContext,
    game_root: &Path,
    strategy_id: &StrategyId,
    enabled: &mut Vec<ProfileModEntry>,
) -> Result<(), AppError>
{
    let plugin = context
        .strategy_plugin(StrategyConcern::LoadOrder, strategy_id)
        .ok_or_else(|| {
            AppError::Usage(format!(
                "load-order strategy `{strategy_id}` has no plugin declared for the load-order concern"
            ))
        })?;
    return apply_custom_load_order_with_plugin(plugin, game_root, strategy_id, enabled);
}

fn apply_custom_load_order_with_plugin(
    plugin: &crate::capabilities::package_store::ExternalPluginSpec,
    game_root: &Path,
    strategy_id: &StrategyId,
    enabled: &mut Vec<ProfileModEntry>,
) -> Result<(), AppError>
{
    if !plugin.declares_operation(crate::capabilities::PluginOperation::ResolveLoadOrder)
    {
        return Err(AppError::Usage(format!(
            "load-order strategy `{strategy_id}` plugin `{}` does not declare `resolve_load_order`",
            plugin.id
        )));
    }
    let entries: Vec<serde_json::Value> = enabled
        .iter()
        .map(|entry| {
            serde_json::json!({
                "id": entry.id,
                "load_order": entry.load_order,
                "config": entry.config.display().to_string(),
            })
        })
        .collect();
    let response = crate::adapter_codecs::CodecSet::invoke_plugin(
        plugin,
        game_root,
        crate::capabilities::PluginOperation::ResolveLoadOrder.id(),
        &serde_json::json!({
            "strategy": strategy_id.as_str(),
            "entries": entries,
        }),
    )?;
    let Some(order) = response.get("order").and_then(serde_json::Value::as_array) else
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` returned no load-order `order` list for strategy `{strategy_id}`",
            plugin.id
        )));
    };
    let mut ids: Vec<String> = Vec::with_capacity(order.len());
    for item in order
    {
        let Some(id) = item.as_str() else
        {
            return Err(AppError::Usage(format!(
                "plugin `{}` load-order `order` must contain strings",
                plugin.id
            )));
        };
        ids.push(id.to_string());
    }
    if ids.len() != enabled.len()
        || ids.iter().collect::<std::collections::BTreeSet<_>>().len() != ids.len()
        || !enabled
            .iter()
            .all(|entry| ids.iter().any(|id| id == &entry.id))
    {
        return Err(AppError::Usage(format!(
            "plugin `{}` load-order `order` must be an exact permutation of the enabled mod ids",
            plugin.id
        )));
    }
    let positions: BTreeMap<String, usize> = ids
        .into_iter()
        .enumerate()
        .map(|(position, id)| (id, position))
        .collect();
    enabled.sort_by_key(|entry| {
        positions
            .get(&entry.id)
            .copied()
            .unwrap_or(usize::MAX)
    });
    return Ok(());
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn entry(id: &str, load_order: i32) -> ProfileModEntry
    {
        let mut entry = ProfileModEntry::default();
        entry.id = id.to_string();
        entry.enabled = true;
        entry.load_order = load_order;
        entry.config = std::path::PathBuf::from(format!("{id}/mod.json"));
        return entry;
    }

    #[test]
    fn each_load_order_strategy_orders_entries_its_way()
    {
        use crate::game::LoadOrderStrategy;
        let mut priority = vec![entry("zeta", 10), entry("alpha", 20)];
        sort_enabled_entries(&mut priority, LoadOrderStrategy::ModLoaderPriority);
        let ids: Vec<&str> = priority.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["zeta", "alpha"]);

        let mut alphabetical = vec![entry("zeta", 10), entry("alpha", 20)];
        sort_enabled_entries(&mut alphabetical, LoadOrderStrategy::AsiAlpha);
        let ids: Vec<&str> = alphabetical.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["alpha", "zeta"]);

        let mut unordered = vec![entry("zeta", 10), entry("alpha", 20)];
        sort_enabled_entries(&mut unordered, LoadOrderStrategy::None);
        let ids: Vec<&str> = unordered.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["zeta", "alpha"]);
    }
}

#[cfg(test)]
mod strategy_plugin_tests
{
    use super::*;
    use crate::prelude::{PathBuf, fs};
    use crate::test_support::{stub_plugin, test_fixture_root};

    fn mod_entry(id: &str, load_order: i32) -> ProfileModEntry
    {
        let mut entry = ProfileModEntry::default();
        entry.id = id.to_string();
        entry.enabled = true;
        entry.load_order = load_order;
        entry.config = PathBuf::from(format!("{id}/mod.json"));
        return entry;
    }

    #[test]
    fn custom_load_order_plugin_orders_entries_and_validates_the_permutation()
    {
        let root = test_fixture_root("load-order-plugin");
        let plugin = stub_plugin(
            &root.join("plugin"),
            "seventh.load-order",
            &["resolve_load_order"],
            "{\"order\":[\"zeta\",\"alpha\"]}",
        );
        let strategy_id = StrategyId::parse("seventh-order").expect("valid strategy id");
        let mut enabled = vec![mod_entry("alpha", 10), mod_entry("zeta", 20)];
        apply_custom_load_order_with_plugin(&plugin, &root, &strategy_id, &mut enabled)
            .expect("custom load order applies");
        let ids: Vec<&str> = enabled.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["zeta", "alpha"]);

        let bad_plugin = stub_plugin(
            &root.join("bad-plugin"),
            "seventh.bad-order",
            &["resolve_load_order"],
            "{\"order\":[\"zeta\",\"zeta\"]}",
        );
        let mut enabled = vec![mod_entry("alpha", 10), mod_entry("zeta", 20)];
        let bad_id = StrategyId::parse("bad-order").expect("valid strategy id");
        let error =
            apply_custom_load_order_with_plugin(&bad_plugin, &root, &bad_id, &mut enabled)
                .expect_err("duplicate order id is refused");
        assert!(error.to_string().contains("exact permutation"), "{error}");
        fs::remove_dir_all(&root).expect("remove fixture root");
    }
}
