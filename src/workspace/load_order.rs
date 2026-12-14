use crate::prelude::*;
use crate::planning::LoadOrderConstraint;

mod constraint_report;
mod oriented;
mod profile_solve;
mod mod_matching;
mod mod_config_constraints;
mod readme_constraints;
mod metadata_constraints;
mod catalog_constraints;
mod loot_constraints;
mod loot_import;

pub(crate) use self::constraint_report::{
    ConstraintReport, LOAD_ORDER_STATUS_APPLIED, LOAD_ORDER_STATUS_MISSING, LOAD_ORDER_STATUS_SAME_MOD,
    report_for_constraint,
};
use self::constraint_report::{LOAD_ORDER_STATUS_BLOCKED, LOAD_ORDER_STATUS_IN_CYCLE};
use self::oriented::Oriented;
use self::profile_solve::{ExtraOrderInputs, enabled_entries, plan_load_order_under};
pub(crate) use self::mod_matching::{
    MatchableMod, match_mods, matchable_for, matchable_mods, normalize_match_text, solve_matchable_mods,
};
use self::mod_config_constraints::{ConstraintSink, ModConfigSources, add_mod_config_constraints};
use self::readme_constraints::{ReadmeOrderContext, readme_order_edges};
use self::metadata_constraints::{MetadataSource, add_declared_metadata_constraints};
use self::catalog_constraints::add_catalog_constraints;
use self::loot_constraints::build_loot_constraints;
#[cfg(test)]
use self::loot_constraints::{LOAD_ORDER_CONSTRAINT_LOOT, LootRuleBatch};
pub(crate) use self::loot_import::import_loot_order;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct OrderedMod
{
    pub(crate) id: String,
    pub(crate) current_order: i32,
    pub(crate) suggested_order: i32,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LoadOrderReport
{
    pub(crate) profile: String,
    /// Every enabled mod in the order the solver proposes.
    pub(crate) order: Vec<OrderedMod>,
    /// Ordering rules considered, with the evidence and whether they held.
    pub(crate) constraints: Vec<ConstraintReport>,
    /// Ids in an unsatisfiable ordering cycle; empty when the order is valid.
    pub(crate) cycle: Vec<String>,
}

/// Compute a load order for a profile from adapter-neutral ordering edges.
/// Sources today: each mod config's `priority_above` list, and the SA
/// compatibility catalog's `priority_above` rules. Readme `load after`
/// instructions and external tools can feed the same solver later.
pub(crate) fn plan_load_order(
    game_root: &Path,
    profile_name: &str,
) -> Result<LoadOrderReport, AppError>
{
    return plan_load_order_with(game_root, profile_name, &[], Vec::new());
}

/// As `plan_load_order`, plus constraints and reports supplied by a caller
/// (today the LOOT importer). Extra constraints take part in the same solve
/// and get the same `applied`/`in-cycle` status treatment.
pub(crate) fn plan_load_order_with(
    game_root: &Path,
    profile_name: &str,
    extra_constraints: &[LoadOrderConstraint],
    extra_reports: Vec<ConstraintReport>,
) -> Result<LoadOrderReport, AppError>
{
    let extra = ExtraOrderInputs { rules: None, constraints: extra_constraints, reports: extra_reports };
    return plan_load_order_under(game_root, profile_name, extra);
}

/// The ids a candidate set of profile rules would leave in an ordering
/// cycle, with every other constraint as stored, so a rule that closes one
/// is refused before it is stored.
pub(crate) fn order_cycle_under_rules(
    game_root: &Path,
    profile_name: &str,
    rules: &[ProfileOrderRule],
) -> Result<Vec<String>, AppError>
{
    let extra = ExtraOrderInputs { rules: Some(rules), constraints: &[], reports: Vec::new() };
    return Ok(plan_load_order_under(game_root, profile_name, extra)?.cycle);
}

/// Persist the proposed order, refusing when the constraints contain a cycle:
/// there is no defensible order to write in that case.
pub(crate) fn apply_load_order(
    game_root: &Path,
    profile_name: &str,
) -> Result<LoadOrderReport, AppError>
{
    let report = plan_load_order(game_root, profile_name)?;
    if !report.cycle.is_empty()
    {
        return Err(AppError::Usage(format!(
            "cannot apply load order: unsatisfiable cycle involving {}",
            report.cycle.join(", ")
        )));
    }
    let ordered_ids: Vec<String> = report.order.iter().map(|entry| entry.id.clone()).collect();
    set_profile_mod_order_list(game_root, profile_name, &ordered_ids)?;
    return plan_load_order(game_root, profile_name);
}

#[cfg(test)]
mod tests;
