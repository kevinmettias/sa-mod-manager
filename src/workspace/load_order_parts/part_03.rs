
impl RelativeOrder
{
    fn is_entry_load_after(self) -> bool
    {
        return matches!(self, RelativeOrder::EntryAfter);
    }
}

/// `after` means the named mod loads first; `before` means this mod does.
fn readme_order_direction(kind: &str) -> Option<RelativeOrder>
{
    return match kind
    {
        "after" => Some(RelativeOrder::EntryAfter),
        "before" => Some(RelativeOrder::EntryBefore),
        _ => None,
    };
}

fn readme_order_pair(entry_id: &str, other: &str, order: RelativeOrder) -> Oriented
{
    if order.is_entry_load_after()
    {
        return Oriented { before: other.to_string(), after: entry_id.to_string() };
    }
    return Oriented { before: entry_id.to_string(), after: other.to_string() };
}

/// Forge/NeoForge `ordering = BEFORE|AFTER` declarations become the same
/// ordering edges as a hand-written rule; their evidence is the metadata file.
/// One mod's metadata to turn into ordering edges.
struct MetadataSource<'a>
{
    entry: &'a ProfileModEntry,
    config: &'a ModConfigJson,
    matchable: &'a [MatchableMod],
}

fn add_declared_metadata_constraints(
    source: MetadataSource<'_>,
    sink: ConstraintSink<'_>,
)
{
    let MetadataSource {
        entry,
        config,
        matchable,
    } = source;
    let ConstraintSink {
        constraints,
        reports,
    } = sink;
    for metadata in &config.package_metadata
    {
        for dependency in &metadata.dependencies
        {
            let Some(dependency_order) = declared_dependency_order(&dependency.kind)
            else
            {
                continue;
            };
            let matched = match_mods(matchable, &dependency.id);
            let oriented =
                declared_pair(dependency_order, &dependency.id, &entry.id);
            if matched.is_empty()
            {
                reports.push(ConstraintReport {
                    id: format!("{}:{}:{}", metadata.format, entry.id, dependency.id),
                    before: oriented.before,
                    after: oriented.after,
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
                let oriented =
                    declared_pair(dependency_order, &other, &entry.id);
                let constraint = LoadOrderConstraint {
                    id: format!("{}:{}:{}:{}", metadata.format, entry.id, dependency.id, other),
                    before: oriented.before,
                    after: oriented.after,
                    reason: format!(
                        "{} declares {} {} {}",
                        metadata.format, entry.id, dependency.kind, dependency.id
                    ),
                    evidence: metadata.source.clone(),
                    source: "mod-metadata".to_string(),
                };
                let report_for_constraint_value_2 = report_for_constraint(&constraint, "");
                reports.push(report_for_constraint_value_2);
                constraints.push(constraint);
            }
        }
    }
}

/// Which side of a declared `after`/`before` dependency loads first.
#[derive(Clone, Copy)]
enum DeclaredOrder
{
    OtherFirst,
    EntryFirst,
}

/// The declared order a dependency kind names.
fn declared_dependency_order(kind: &str) -> Option<DeclaredOrder>
{
    return match kind
    {
        "after" => Some(DeclaredOrder::OtherFirst),
        "before" => Some(DeclaredOrder::EntryFirst),
        _ => None,
    };
}

/// The ordered pair for a declared dependency.
fn declared_pair(order: DeclaredOrder, other: &str, entry_id: &str) -> Oriented
{
    if matches!(order, DeclaredOrder::OtherFirst)
    {
        return Oriented { before: other.to_string(), after: entry_id.to_string() };
    }
    return Oriented { before: entry_id.to_string(), after: other.to_string() };
}

fn add_catalog_constraints(
    game_root: &Path,
    matchable: &[MatchableMod],
    constraints: &mut Vec<LoadOrderConstraint>,
    reports: &mut Vec<ConstraintReport>,
)
{
    let Some(install) = discover_install_at(game_root) else
    {
        return;
    };
    for rule in super::priority_constraints()
    {
        if !rule.is_applicable_to(install.adapter)
        {
            continue;
        }
        let above = match_mods(matchable, &rule.above);
        let below = match_mods(matchable, &rule.below);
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
                let report_for_constraint_value = report_for_constraint(&constraint, "");
                reports.push(report_for_constraint_value);
                constraints.push(constraint);
            }
        }
    }
}

pub(crate) fn report_for_constraint(constraint: &LoadOrderConstraint, status: &str) -> ConstraintReport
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
pub(crate) struct MatchableMod
{
    pub(crate) id: String,
    pub(crate) haystack: String,
    /// Whether the mod takes part in the solve. A disabled mod is listed too,
    /// so a token naming its id resolves to it alone (and, inactive, to
    /// nothing) instead of falling back to every mod whose name contains it.
    pub(crate) active: bool,
}

/// The text a rule token may match for one mod: its id, display name, install
/// roots and the ids/names its own package metadata declares. Ecosystem ids
/// (Fabric/Forge `modId`) often differ from the manager's library id, so
/// metadata is part of the haystack too.
pub(crate) fn matchable_for(id: &str, config: Option<&ModConfigJson>) -> MatchableMod
{
    let mut parts = vec![id.to_string()];
    if let Some(config) = config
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
        for metadata in &config.package_metadata
        {
            if let Some(metadata_id) = &metadata.id
            {
                parts.push(metadata_id.clone());
            }
            if let Some(metadata_name) = &metadata.name
            {
                parts.push(metadata_name.clone());
            }
        }
    }
    return MatchableMod {
        id: id.to_string(),
        haystack: normalize_match_text(&parts.join(" ")),
        active: true,
    };
}

pub(crate) fn matchable_mods(game_root: &Path, enabled: &[&ProfileModEntry]) -> Vec<MatchableMod>
{
    return enabled
        .iter()
        .map(|entry| {
            let config_path = state_directory(game_root)
                .join("mods")
                .join(&entry.id)
                .join("mod.json");
            let config = read_mod_config_json(&config_path).ok();
            return matchable_for(&entry.id, config.as_ref());
        })
        .collect();
}

/// The enabled mods a solve's rule tokens match, plus the profile's disabled
/// mods as inactive entries. A rule naming a disabled mod by id then waits for
/// it; matching only enabled mods let the token fall back to substrings and
/// move a namesake (`fix_hd` for a rule about `fix`) no rule names.
pub(crate) fn solve_matchable_mods(
    game_root: &Path,
    profile: &ProfileJson,
    enabled: &[&ProfileModEntry],
) -> Vec<MatchableMod>
{
    let mut matchable = matchable_mods(game_root, enabled);
    for entry in profile.mods.iter().filter(|entry| !entry.enabled)
    {
        let mut inactive = matchable_for(&entry.id, None);
        inactive.active = false;
        matchable.push(inactive);
    }
    return matchable;
}

/// Lowercase and treat `_`, `-` and `.` as spaces so `proper_fixes` matches
/// `Proper Fixes` and `priority-proper-fixes` style tokens stay equivalent.
pub(crate) fn normalize_match_text(value: &str) -> String
{
    let mapped: String = value
        .to_ascii_lowercase()
        .chars()
        .map(|character| {
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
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

/// Mods matching a token. An exact normalized id match wins so a short
/// fragment cannot drag in unrelated mods when the exact id is present.
pub(crate) fn match_mods(matchable: &[MatchableMod], token: &str) -> Vec<String>
{
    let token = normalize_match_text(token);
    if token.is_empty()
    {
        return Vec::new();
    }
    let exact: Vec<&MatchableMod> = matchable
        .iter()
        .filter(|entry| normalize_match_text(&entry.id) == token)
        .collect();
    if !exact.is_empty()
    {
        // A token that is a mod's id means that mod alone, active or not.
        return exact
            .into_iter()
            .filter(|entry| entry.active)
            .map(|entry| entry.id.clone())
            .collect();
    }
    return matchable
        .iter()
        .filter(|entry| entry.active && entry.haystack.contains(&token))
        .map(|entry| entry.id.clone())
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;
    include!("sections/part_01.rs");
    include!("sections/part_02.rs");
    include!("sections/part_03.rs");
    include!("sections/part_04.rs");
    include!("sections/part_05.rs");
    include!("sections/part_06.rs");
    include!("sections/part_07.rs");
    include!("sections/part_08.rs");
    include!("sections/part_09.rs");
    include!("sections/part_10.rs");
    include!("sections/part_11.rs");
    include!("sections/part_12.rs");
    include!("sections/part_13.rs");
    include!("sections/part_14.rs");
    include!("sections/part_15.rs");
    include!("sections/part_16.rs");
    include!("sections/part_17.rs");
    include!("sections/part_18.rs");
    include!("sections/part_19.rs");
    include!("sections/part_20.rs");
    include!("sections/part_21.rs");
    include!("sections/part_22.rs");
    include!("sections/part_23.rs");
    include!("sections/part_24.rs");
    include!("sections/part_25.rs");
    include!("sections/part_26.rs");
    include!("sections/part_27.rs");
    include!("sections/part_28.rs");
}
