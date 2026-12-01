use crate::prelude::*;
use crate::planning::{LoadOrderConstraint, solve_load_order};

const LOAD_ORDER_CONSTRAINT_CATALOG: &str = "catalog";
const LOAD_ORDER_CONSTRAINT_MOD_CONFIG: &str = "mod-config";
const LOAD_ORDER_STATUS_APPLIED: &str = "applied";
const LOAD_ORDER_STATUS_IN_CYCLE: &str = "in-cycle";
const LOAD_ORDER_STATUS_MISSING: &str = "missing-mod";
const LOAD_ORDER_STATUS_SAME_MOD: &str = "same-mod";

#[derive(Clone, Debug, Serialize)]
pub(crate) struct OrderedMod
{
    pub(crate) id: String,
    pub(crate) current_order: i32,
    pub(crate) suggested_order: i32,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ConstraintReport
{
    pub(crate) id: String,
    pub(crate) before: String,
    pub(crate) after: String,
    pub(crate) source: String,
    pub(crate) reason: String,
    pub(crate) evidence: String,
    pub(crate) status: String,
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
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let mut enabled: Vec<&ProfileModEntry> =
        profile.mods.iter().filter(|entry| entry.enabled).collect();
    enabled.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let ordered_ids: Vec<String> = enabled.iter().map(|entry| entry.id.clone()).collect();
    let matchable = matchable_mods(game_root, &enabled);
    let mut constraints: Vec<LoadOrderConstraint> = Vec::new();
    let mut reports: Vec<ConstraintReport> = Vec::new();

    add_mod_config_constraints(game_root, &enabled, &matchable, &mut constraints, &mut reports);
    add_catalog_constraints(game_root, &matchable, &mut constraints, &mut reports);

    let solution = solve_load_order(&ordered_ids, &constraints);
    for report in &mut reports
    {
        if !report.status.is_empty()
        {
            continue;
        }
        let in_cycle = solution.cycle.iter().any(|id| id == &report.before)
            && solution.cycle.iter().any(|id| id == &report.after);
        report.status = if in_cycle
        {
            LOAD_ORDER_STATUS_IN_CYCLE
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

/// Names from a mature tool's ordered list. MO2 `modlist.txt` marks enabled
/// entries with `+` (top = highest priority, so callers reverse it), disabled
/// with `-` and separators with `*`. A plain list is load order first-to-last.
pub(crate) fn parse_import_list(text: &str, mo2: bool) -> Vec<String>
{
    let mut names = Vec::new();
    for raw in text.lines()
    {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#')
        {
            continue;
        }
        let line = if mo2
        {
            let mut chars = line.chars();
            match chars.next()
            {
                Some('+') => chars.as_str().trim(),
                Some('-') | Some('*') => continue,
                _ => line,
            }
        }
        else
        {
            // Bethesda `plugins.txt` marks enabled plugins with `*`; the rest
            // of the line is still the plugin name.
            line.strip_prefix('*').unwrap_or(line).trim()
        };
        let name = line.trim().trim_matches('"').trim();
        if !name.is_empty()
        {
            names.push(name.to_string());
        }
    }
    return names;
}

pub(crate) struct ImportedOrder
{
    pub(crate) matched: Vec<String>,
    pub(crate) unmatched: Vec<String>,
}

/// Apply an external ordered list (MO2 `modlist.txt`, a LOOT-style export or a
/// plain list) to the profile. Listed enabled mods come first in file order
/// (reversed for MO2's top-is-highest convention); unlisted enabled mods keep
/// their current relative order after them. Unmatched names are reported.
pub(crate) fn import_profile_order(
    game_root: &Path,
    profile_name: &str,
    path: &Path,
    mo2: bool,
) -> Result<ImportedOrder, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)
        .with_context(|| format!("read import list {}", path.display()))?;
    let profile_path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&profile_path)?;
    let mut enabled: Vec<&ProfileModEntry> =
        profile.mods.iter().filter(|entry| entry.enabled).collect();
    enabled.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    let matchable = matchable_mods(game_root, &enabled);
    let mut matched = Vec::new();
    let mut unmatched = Vec::new();
    for name in parse_import_list(&text, mo2)
    {
        let candidates = match_enabled_ids(&matchable, &name);
        let Some(id) = candidates.first().cloned() else {
            unmatched.push(name);
            continue;
        };
        if !matched.contains(&id)
        {
            matched.push(id);
        }
    }
    if mo2
    {
        matched.reverse();
    }
    let mut order = matched.clone();
    for entry in &enabled
    {
        if !order.contains(&entry.id)
        {
            order.push(entry.id.clone());
        }
    }
    set_profile_mod_order_list(game_root, profile_name, &order)?;
    return Ok(ImportedOrder { matched, unmatched });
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

fn add_mod_config_constraints(
    game_root: &Path,
    enabled: &[&ProfileModEntry],
    matchable: &[MatchableMod],
    constraints: &mut Vec<LoadOrderConstraint>,
    reports: &mut Vec<ConstraintReport>,
)
{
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
            let matched = match_enabled_ids(matchable, token);
            let report_id = format!("{}:priority_above:{token}", entry.id);
            for before in &matched
            {
                let constraint = LoadOrderConstraint {
                    id: format!("{report_id}:{before}"),
                    before: before.clone(),
                    after: entry.id.clone(),
                    reason: format!("{} lists {token} in priority_above", entry.id),
                    evidence: config_path.display().to_string(),
                    source: LOAD_ORDER_CONSTRAINT_MOD_CONFIG.to_string(),
                };
                reports.push(report_for_constraint(&constraint, if before == &entry.id {
                    LOAD_ORDER_STATUS_SAME_MOD
                } else {
                    ""
                }));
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
        add_declared_metadata_constraints(entry, &config, matchable, constraints, reports);
    }
}

/// Forge/NeoForge `ordering = BEFORE|AFTER` declarations become the same
/// ordering edges as a hand-written rule; their evidence is the metadata file.
fn add_declared_metadata_constraints(
    entry: &ProfileModEntry,
    config: &ModConfigJson,
    matchable: &[MatchableMod],
    constraints: &mut Vec<LoadOrderConstraint>,
    reports: &mut Vec<ConstraintReport>,
)
{
    for metadata in &config.package_metadata
    {
        for dependency in &metadata.dependencies
        {
            let dependency_loads_first = match dependency.kind.as_str()
            {
                "after" => true,
                "before" => false,
                _ => continue,
            };
            let matched = match_enabled_ids(matchable, &dependency.id);
            let (before_id, after_id) = if dependency_loads_first
            {
                (dependency.id.clone(), entry.id.clone())
            }
            else
            {
                (entry.id.clone(), dependency.id.clone())
            };
            if matched.is_empty()
            {
                reports.push(ConstraintReport {
                    id: format!("{}:{}:{}", metadata.format, entry.id, dependency.id),
                    before: before_id,
                    after: after_id,
                    source: "mod-metadata".to_string(),
                    reason: format!(
                        "{} declares {} {}",
                        metadata.format, entry.id, dependency.kind
                    ),
                    evidence: metadata.source.clone(),
                    status: LOAD_ORDER_STATUS_MISSING.to_string(),
                });
                continue;
            }
            for other in matched
            {
                let (before, after) = if dependency_loads_first
                {
                    (other.clone(), entry.id.clone())
                }
                else
                {
                    (entry.id.clone(), other.clone())
                };
                let constraint = LoadOrderConstraint {
                    id: format!("{}:{}:{}:{}", metadata.format, entry.id, dependency.id, other),
                    before,
                    after,
                    reason: format!(
                        "{} declares {} {} {}",
                        metadata.format, entry.id, dependency.kind, dependency.id
                    ),
                    evidence: metadata.source.clone(),
                    source: "mod-metadata".to_string(),
                };
                reports.push(report_for_constraint(&constraint, ""));
                constraints.push(constraint);
            }
        }
    }
}

fn add_catalog_constraints(
    game_root: &Path,
    matchable: &[MatchableMod],
    constraints: &mut Vec<LoadOrderConstraint>,
    reports: &mut Vec<ConstraintReport>,
)
{
    let sa_install = discover_install_at(game_root)
        .map(|install| install.adapter == GameAdapterId::GtaSa)
        .unwrap_or(false);
    if !sa_install
    {
        return;
    }
    for rule in super::priority_constraints()
    {
        let above = match_enabled_ids(matchable, &rule.above);
        let below = match_enabled_ids(matchable, &rule.below);
        if above.is_empty() || below.is_empty()
        {
            reports.push(ConstraintReport {
                id: rule.id.clone(),
                before: rule.below.clone(),
                after: rule.above.clone(),
                source: LOAD_ORDER_CONSTRAINT_CATALOG.to_string(),
                reason: format!("{} above {}", rule.above, rule.below),
                evidence: rule.id.clone(),
                status: LOAD_ORDER_STATUS_MISSING.to_string(),
            });
            continue;
        }
        for above_id in &above
        {
            for below_id in &below
            {
                let constraint = LoadOrderConstraint {
                    id: format!("{}:{below_id}->{above_id}", rule.id),
                    before: below_id.clone(),
                    after: above_id.clone(),
                    reason: format!("{} above {}", rule.above, rule.below),
                    evidence: rule.id.clone(),
                    source: LOAD_ORDER_CONSTRAINT_CATALOG.to_string(),
                };
                reports.push(report_for_constraint(&constraint, ""));
                constraints.push(constraint);
            }
        }
    }
}

fn report_for_constraint(constraint: &LoadOrderConstraint, status: &str) -> ConstraintReport
{
    return ConstraintReport {
        id: constraint.id.clone(),
        before: constraint.before.clone(),
        after: constraint.after.clone(),
        source: constraint.source.clone(),
        reason: constraint.reason.clone(),
        evidence: constraint.evidence.clone(),
        status: status.to_string(),
    };
}

/// One enabled mod and the text a rule token may match: its id, its display
/// name and every install root's source/target. Catalog tokens were authored
/// against ModLoader folder names (`RoSA Project Evolved`), which are often not
/// the mod id, so matching only ids would report present mods as missing.
struct MatchableMod
{
    id: String,
    haystack: String,
}

fn matchable_mods(game_root: &Path, enabled: &[&ProfileModEntry]) -> Vec<MatchableMod>
{
    return enabled
        .iter()
        .map(|entry| {
            let mut parts = vec![entry.id.clone()];
            let config_path = state_directory(game_root)
                .join("mods")
                .join(&entry.id)
                .join("mod.json");
            if let Ok(config) = read_mod_config_json(&config_path)
            {
                if let Some(name) = &config.name
                {
                    parts.push(name.clone());
                }
                for root in &config.install_roots
                {
                    parts.push(root.source.clone());
                    parts.push(root.target.clone());
                }
            }
            return MatchableMod {
                id: entry.id.clone(),
                haystack: normalize_match_text(&parts.join(" ")),
            };
        })
        .collect();
}

/// Lowercase and treat `_`, `-` and `.` as spaces so `proper_fixes` matches
/// `Proper Fixes` and `priority-proper-fixes` style tokens stay equivalent.
fn normalize_match_text(value: &str) -> String
{
    let mapped: String = value
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            if character == '_' || character == '-' || character == '.'
            {
                ' '
            }
            else
            {
                character
            }
        })
        .collect();
    return mapped.split_whitespace().collect::<Vec<_>>().join(" ");
}

/// Enabled mods matching a token. An exact normalized id match wins so a short
/// fragment cannot drag in unrelated mods when the exact id is present.
fn match_enabled_ids(matchable: &[MatchableMod], token: &str) -> Vec<String>
{
    let token = normalize_match_text(token);
    if token.is_empty()
    {
        return Vec::new();
    }
    let exact: Vec<String> = matchable
        .iter()
        .filter(|entry| normalize_match_text(&entry.id) == token)
        .map(|entry| entry.id.clone())
        .collect();
    if !exact.is_empty()
    {
        return exact;
    }
    return matchable
        .iter()
        .filter(|entry| entry.haystack.contains(&token))
        .map(|entry| entry.id.clone())
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn matchable(values: &[&str]) -> Vec<MatchableMod>
    {
        return values
            .iter()
            .map(|value| MatchableMod {
                id: value.to_string(),
                haystack: normalize_match_text(value),
            })
            .collect();
    }

    #[test]
    fn external_lists_parse_plain_and_mo2_formats()
    {
        assert_eq!(
            parse_import_list("first\n# comment\n\n\"second\"\n", false),
            vec!["first".to_string(), "second".to_string()]
        );
        assert_eq!(
            parse_import_list("+HighPriority\n-Skipped\n*Separator\n+LowPriority\n", true),
            vec!["HighPriority".to_string(), "LowPriority".to_string()]
        );
    }

    #[test]
    fn bethesda_plugins_txt_markers_are_stripped()
    {
        assert_eq!(
            parse_import_list(
                "# This file was automatically generated\n*Skyrim.esm\n*Update.esm\n",
                false
            ),
            vec!["Skyrim.esm".to_string(), "Update.esm".to_string()]
        );
    }

    #[test]
    fn exact_id_match_wins_over_substring()
    {
        let mods = matchable(&["rosa", "rosa-project-evolved", "proper-fixes"]);
        assert_eq!(match_enabled_ids(&mods, "rosa"), vec!["rosa".to_string()]);
        assert_eq!(
            match_enabled_ids(&mods, "proper_fixes"),
            vec!["proper-fixes".to_string()]
        );
        assert_eq!(
            match_enabled_ids(&mods, "project"),
            vec!["rosa-project-evolved".to_string()]
        );
        assert!(match_enabled_ids(&mods, "absent").is_empty());
    }

    #[test]
    fn root_targets_let_folder_named_rules_find_the_mod()
    {
        let mods = vec![
            MatchableMod {
                id: "rosa_evolved_june".to_string(),
                haystack: normalize_match_text(
                    "rosa_evolved_june modloader/RoSA Project Evolved",
                ),
            },
            MatchableMod {
                id: "proper_fixes_for_rosa_evolved".to_string(),
                haystack: normalize_match_text("proper_fixes_for_rosa_evolved modloader/Proper Fixes"),
            },
        ];
        assert_eq!(
            match_enabled_ids(&mods, "RoSA Project Evolved"),
            vec!["rosa_evolved_june".to_string()]
        );
        assert_eq!(
            match_enabled_ids(&mods, "Proper Fixes"),
            vec!["proper_fixes_for_rosa_evolved".to_string()]
        );
    }
}
