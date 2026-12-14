use crate::prelude::*;
use crate::parsing::LootGroupRule;
use crate::planning::{LoadOrderConstraint, solve_load_order};

const LOAD_ORDER_CONSTRAINT_CATALOG: &str = "catalog";
const LOAD_ORDER_CONSTRAINT_MOD_CONFIG: &str = "mod-config";
const LOAD_ORDER_CONSTRAINT_LOOT: &str = "loot";
const LOAD_ORDER_CONSTRAINT_README: &str = "readme";
/// LOOT assigns every plugin to its `default` group unless a rule names one.
const LOOT_DEFAULT_GROUP: &str = "default";
pub(crate) const LOAD_ORDER_STATUS_APPLIED: &str = "applied";
const LOAD_ORDER_STATUS_IN_CYCLE: &str = "in-cycle";
const LOAD_ORDER_STATUS_BLOCKED: &str = "blocked-by-cycle";
pub(crate) const LOAD_ORDER_STATUS_MISSING: &str = "missing-mod";
pub(crate) const LOAD_ORDER_STATUS_SAME_MOD: &str = "same-mod";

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
            super::profile_rules::persist_loot_rules(game_root, profile_name, &batch.constraints, &evidence)?;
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

/// What a caller adds to a profile's stored ordering inputs: profile rules
/// in place of the stored ones, and constraints with their reports.
struct ExtraOrderInputs<'a>
{
    rules: Option<&'a [ProfileOrderRule]>,
    constraints: &'a [LoadOrderConstraint],
    reports: Vec<ConstraintReport>,
}

fn plan_load_order_under(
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
    super::profile_rules::add_profile_rule_constraints(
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

fn enabled_entries(game_root: &Path, profile_name: &str) -> Result<Vec<ProfileModEntry>, AppError>
{
    let path = state_directory(game_root)
        .join("profiles")
        .join(format!("{profile_name}.json"));
    let profile = read_profile_json(&path)?;
    let mut enabled: Vec<ProfileModEntry> =
        profile.mods.into_iter().filter(|entry| entry.enabled).collect();
    enabled.sort_by(|left, right| {
        left.load_order
            .cmp(&right.load_order)
            .then_with(|| left.id.cmp(&right.id))
    });
    return Ok(enabled);
}

struct LootRuleBatch
{
    constraints: Vec<LoadOrderConstraint>,
    reports: Vec<ConstraintReport>,
    unmatched: Vec<String>,
    /// Group names a `groups:` rule references but no plugin entry assigns,
    /// so a masterlist group defined elsewhere is visible rather than ignored.
    unmatched_groups: Vec<String>,
}

/// LOOT rule vocabulary translated into solver terms: `after` and `req` make
/// the target load first; `before` makes the subject load first.
#[derive(Clone, Copy)]
enum LootRelation
{
    After,
    Before,
    Required,
}

struct Oriented
{
    before: String,
    after: String,
}

impl LootRelation
{
    fn label(self) -> &'static str
    {
        return match self
        {
            Self::After => "after",
            Self::Before => "before",
            Self::Required => "required",
        };
    }

    /// `(before, after)` for this relation between a target and its subject.
    fn orient(self, target: &str, subject: &str) -> Oriented
    {
        return if matches!(self, Self::Before)
        {
            Oriented { before: subject.to_string(), after: target.to_string() }
        }
        else
        {
            Oriented { before: target.to_string(), after: subject.to_string() }
        };
    }
}

/// One rule being turned into edges, kept together so each push names the
/// rule it came from.
struct LootRuleRef<'a>
{
    subject: &'a str,
    relation: LootRelation,
    target: &'a str,
}

struct LootEdges<'a>
{
    matchable: &'a [MatchableMod],
    evidence: &'a str,
    constraints: Vec<LoadOrderConstraint>,
    reports: Vec<ConstraintReport>,
    unmatched: Vec<String>,
    unmatched_groups: Vec<String>,
    seen_edges: BTreeSet<(String, String)>,
}
