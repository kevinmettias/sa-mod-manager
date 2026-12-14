//! Ordering constraints from each enabled mod's config: its `priority_above` list, then its readme and declared metadata.

use crate::planning::LoadOrderConstraint;
use super::{ProfileModEntry, MatchableMod, ConstraintReport, Path, state_directory, read_mod_config_json, match_mods, report_for_constraint, LOAD_ORDER_STATUS_MISSING, readme_order_edges, ReadmeOrderContext, add_declared_metadata_constraints, MetadataSource, LOAD_ORDER_STATUS_SAME_MOD};

pub(super) const LOAD_ORDER_CONSTRAINT_MOD_CONFIG: &str = "mod-config";

/// The mods a constraint pass reads and the edges/reports it writes.
pub(super) struct ModConfigSources<'a>
{
    pub(super) enabled: &'a [&'a ProfileModEntry],
    pub(super) matchable: &'a [MatchableMod],
}

pub(super) struct ConstraintSink<'a>
{
    pub(super) constraints: &'a mut Vec<LoadOrderConstraint>,
    pub(super) reports: &'a mut Vec<ConstraintReport>,
}

pub(super) fn add_mod_config_constraints(
    game_root: &Path,
    sources: ModConfigSources<'_>,
    sink: ConstraintSink<'_>,
)
{
    let ModConfigSources { enabled, matchable } = sources;
    let ConstraintSink {
        constraints,
        reports,
    } = sink;
    for entry in enabled
    {
        let config_path = state_directory(game_root)
            .join("mods")
            .join(&entry.id)
            .join("mod.json");
        let Ok(config) = read_mod_config_json(&config_path) else {
            continue;
        };
        for token in &config.priority_above
        {
            let matched = match_mods(matchable, token);
            let report_id = format!("{}:priority_above:{token}", entry.id);
            for before in &matched
            {
                let mut constraint_id = report_id.clone();
                constraint_id.push(':');
                constraint_id.push_str(before);
                let constraint = LoadOrderConstraint {
                    id: constraint_id,
                    before: before.clone(),
                    after: entry.id.clone(),
                    reason: format!("{} lists {token} in priority_above", entry.id),
                    evidence: config_path.display().to_string(),
                    source: LOAD_ORDER_CONSTRAINT_MOD_CONFIG.to_string(),
                };
                    let constraint_status_value = constraint_status(before, &entry.id);
                let report_for_constraint_value_2 = report_for_constraint(
                    &constraint,
                    constraint_status_value,
                );
                reports.push(report_for_constraint_value_2);
                constraints.push(constraint);
            }
            if matched.is_empty()
            {
                reports.push(ConstraintReport {
                    id: report_id,
                    before: token.clone(),
                    after: entry.id.clone(),
                    source: LOAD_ORDER_CONSTRAINT_MOD_CONFIG.to_string(),
                    reason: format!("{} lists {token} in priority_above", entry.id),
                    evidence: config_path.display().to_string(),
                    status: LOAD_ORDER_STATUS_MISSING.to_string(),
                });
            }
        }
        let readme_edges = readme_order_edges(&ReadmeOrderContext {
            entry_id: &entry.id,
            orders: &config.readme_order,
            matchable,
        });
        constraints.extend(readme_edges.constraints);
        reports.extend(readme_edges.reports);
        add_declared_metadata_constraints(
            MetadataSource {
                entry,
                config: &config,
                matchable,
            },
            ConstraintSink {
                constraints,
                reports,
            },
        );
    }
}

/// The report status for a constraint whose two sides name the same mod.
pub(super) fn constraint_status(before: &str, after: &str) -> &'static str
{
    if before == after
    {
        return LOAD_ORDER_STATUS_SAME_MOD;
    }
    return "";
}
