//! Importing LOOT masterlists and userlists as constraints, previewed or applied to a profile.

use super::{Serialize, Path, PathBuf, DryRun, AppError, LootRules, ErrorContext, read_capped, MAX_CONTROL_FILE_BYTES, merge_loot_rules, parse_loot_rules, enabled_entries, ProfileModEntry, matchable_mods, build_loot_constraints, plan_load_order_with, set_profile_mod_order_list, OrderedMod, ConstraintReport};

/// Import one or more LOOT documents (a masterlist and a userlist, say) as
/// solver constraints and preview or apply the resulting order. Documents are
/// merged the way LOOT merges them (rules union, later group assignment wins),
/// and LOOT's `after`/`before`/`req` edges map directly onto
/// `LoadOrderConstraint`, so LOOT-derived and in-house rules are
/// interchangeable and every edge keeps its evidence.
pub(crate) fn import_loot_order(
    game_root: &Path,
    profile_name: &str,
    paths: &[PathBuf],
    apply: DryRun,
) -> Result<LootImportReport, AppError>
{
    let apply = !apply.is_check();
    let mut rules = LootRules::default();
    let mut evidence = Vec::new();
    for path in paths
    {
        let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
            .with_context(|| format!("read LOOT metadata {}", path.display()))?;
        merge_loot_rules(&mut rules, parse_loot_rules(&text));
        evidence.push(path.display().to_string());
    }
    let evidence = evidence.join(", ");
    let enabled = enabled_entries(game_root, profile_name)?;
    let references: Vec<&ProfileModEntry> = enabled.iter().collect();
    let matchable = matchable_mods(game_root, &references);
    let batch = build_loot_constraints(&rules, &matchable, &evidence);
    let report = plan_load_order_with(game_root, profile_name, &batch.constraints, batch.reports)?;
    let mut applied = false;
    let mut persisted_rules = 0;
    if apply
    {
        if !report.cycle.is_empty()
        {
            return Err(AppError::Usage(format!(
                "cannot apply LOOT order: unsatisfiable cycle involving {}",
                report.cycle.join(", ")
            )));
        }
        let ordered_ids: Vec<String> =
            report.order.iter().map(|entry| entry.id.clone()).collect();
        set_profile_mod_order_list(game_root, profile_name, &ordered_ids)?;
        persisted_rules =
            super::super::profile_rules::persist_loot_rules(game_root, profile_name, &batch.constraints, &evidence)?;
        applied = true;
    }
    return Ok(LootImportReport {
        profile: profile_name.to_string(),
        rules: rules.plugins.len().saturating_add(rules.groups.len()),
        applied,
        persisted_rules,
        order: report.order,
        constraints: report.constraints,
        unmatched: batch.unmatched,
        unmatched_groups: batch.unmatched_groups,
        cycle: report.cycle,
    });
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct LootImportReport
{
    pub(crate) profile: String,
    pub(crate) rules: usize,
    pub(crate) applied: bool,
    pub(crate) persisted_rules: usize,
    pub(crate) order: Vec<OrderedMod>,
    pub(crate) constraints: Vec<ConstraintReport>,
    pub(crate) unmatched: Vec<String>,
    pub(crate) unmatched_groups: Vec<String>,
    pub(crate) cycle: Vec<String>,
}
