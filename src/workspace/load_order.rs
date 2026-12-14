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

impl<'a> LootEdges<'a>
{
    fn into_batch(self) -> LootRuleBatch
    {
        return LootRuleBatch {
            constraints: self.constraints,
            reports: self.reports,
            unmatched: self.unmatched,
            unmatched_groups: self.unmatched_groups,
        };
    }

        /// The edge(s) for one plugin rule, `subject <relation> target`. A target
    /// no enabled mod provides is recorded as a missing rule rather than
    /// dropped.
    fn add_rule(&mut self, subject: &str, relation: LootRelation, target: &str)
    {
        let target = target.trim();
        if target.is_empty()
        {
            return;
        }
        let target_ids = match_mods(self.matchable, target);
        if target_ids.is_empty()
        {
            self.push_missing(subject, relation, target);
            return;
        }
        let subject_ids = match_mods(self.matchable, subject);
        for subject_id in &subject_ids
        {
            for target_id in &target_ids
            {
                let edge = relation.orient(target_id, subject_id);
                self.push_edge(
                    LootRuleRef {
                        subject,
                        relation,
                        target,
                    },
                    edge,
                );
            }
        }
    }

    fn push_missing(&mut self, subject: &str, relation: LootRelation, target: &str)
    {
        let oriented = relation.orient(target, subject);
        let before = oriented.before;
        let after = oriented.after;
        let status = match relation
        {
            LootRelation::Required => "missing-requirement",
            _ => LOAD_ORDER_STATUS_MISSING,
        };
        self.reports.push(ConstraintReport {
            id: format!("loot:{}:{subject}:{target}", relation.label()),
            before,
            after,
            source: LOAD_ORDER_CONSTRAINT_LOOT.to_string(),
            reason: format!("LOOT rule: {subject} {} {target}", relation.label()),
            evidence: self.evidence.to_string(),
            status: status.to_string(),
        });
    }

    fn push_edge(&mut self, rule: LootRuleRef<'_>, edge: Oriented)
    {
        let before = edge.before;
        let after = edge.after;
        if !self.seen_edges.insert((before.clone(), after.clone()))
        {
            return;
        }
        let constraint = LoadOrderConstraint {
            id: format!(
                "loot:{}:{}:{}:{before}->{after}",
                rule.relation.label(),
                rule.subject,
                rule.target
            ),
            before,
            after,
            reason: format!(
                "LOOT rule: {} {} {}",
                rule.subject,
                rule.relation.label(),
                rule.target
            ),
            evidence: self.evidence.to_string(),
            source: LOAD_ORDER_CONSTRAINT_LOOT.to_string(),
        };
        let report = report_for_constraint(&constraint, "");
        self.reports.push(report);
        self.constraints.push(constraint);
    }

    fn add_group_rules(&mut self, rules: &[LootGroupRule], members: &BTreeMap<String, Vec<String>>)
    {
        for group in rules
        {
            let Some(later) = members.get(group.name.trim()) else {
                self.push_unmatched_group(group.name.trim());
                continue;
            };
            for prior in &group.after
            {
                let Some(earlier) = members.get(prior.trim()) else {
                    self.push_unmatched_group(prior.trim());
                    continue;
                };
                self.push_group_edges(
                    (group.name.trim(), prior.trim()),
                    (earlier.as_slice(), later.as_slice()),
                );
            }
        }
    }

    fn push_unmatched_group(&mut self, group: &str)
    {
        if group.is_empty()
        {
            return;
        }
        if self.unmatched_groups.iter().any(|known| known == group)
        {
            return;
        }
        self.unmatched_groups.push(group.to_string());
    }

    fn push_group_edges(&mut self, names: (&str, &str), members: (&[String], &[String]))
    {
        for before_id in members.0
        {
            for after_id in members.1
            {
                self.push_group_edge(names, (before_id, after_id));
            }
        }
    }

    fn push_group_edge(&mut self, names: (&str, &str), ids: (&str, &str))
    {
        let (group, prior) = names;
        let (before, after) = ids;
        if !self.seen_edges.insert((before.to_string(), after.to_string()))
        {
            return;
        }
        let constraint = LoadOrderConstraint {
            id: format!("loot:group:{group}:{prior}:{before}->{after}"),
            before: before.to_string(),
            after: after.to_string(),
            reason: format!("LOOT group `{group}` loads after group `{prior}`"),
            evidence: self.evidence.to_string(),
            source: LOAD_ORDER_CONSTRAINT_LOOT.to_string(),
        };
        let report = report_for_constraint(&constraint, "");
        self.reports.push(report);
        self.constraints.push(constraint);
    }

    fn new(matchable: &'a [MatchableMod], evidence: &'a str) -> Self
    {
        return LootEdges {
            matchable,
            evidence,
            constraints: Vec::new(),
            reports: Vec::new(),
            unmatched: Vec::new(),
            unmatched_groups: Vec::new(),
            seen_edges: BTreeSet::new(),
        };
    }
}

/// Translate LOOT plugin/group rules into ordering edges between the enabled
/// mods that provide the named plugins. A plugin rule's mod is matched through
/// the same id/name/install-root matcher as every other rule source; group
/// `after` edges order every plugin in one group relative to another.
fn build_loot_constraints(
    rules: &LootRules,
    matchable: &[MatchableMod],
    evidence: &str,
) -> LootRuleBatch
{
    let mut edges = LootEdges::new(matchable, evidence);
    let mut plugin_groups: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for rule in &rules.plugins
    {
        let name = rule.name.trim();
        if name.is_empty()
        {
            continue;
        }
        let subject_ids = match_mods(matchable, name);
        if subject_ids.is_empty()
        {
            edges.unmatched.push(name.to_string());
            continue;
        }
        let group = rule
            .group
            .as_deref()
            .map(str::trim)
            .filter(|group| !group.is_empty())
            .unwrap_or(LOOT_DEFAULT_GROUP)
            .to_string();
        plugin_groups.insert(normalize_match_text(name), (group, subject_ids));
        for target in &rule.after
        {
            edges.add_rule(name, LootRelation::After, target);
        }
        for target in &rule.before
        {
            edges.add_rule(name, LootRelation::Before, target);
        }
        for target in &rule.required
        {
            edges.add_rule(name, LootRelation::Required, target);
        }
    }
    let mut members = group_members(&plugin_groups);
    // LOOT assigns every plugin to `default` unless a rule names a group, so
    // an unlisted mod must receive `default`-group edges too.
    let assigned: BTreeSet<String> = members.values().flatten().cloned().collect();
    let default_members = members.entry(LOOT_DEFAULT_GROUP.to_string()).or_default();
    for mod_ in matchable
    {
        if !assigned.contains(&mod_.id)
        {
            default_members.push(mod_.id.clone());
        }
    }
    edges.add_group_rules(&rules.groups, &members);
    return edges.into_batch();
}

/// Every mod id in each LOOT group, deduplicated.
fn group_members(plugin_groups: &BTreeMap<String, (String, Vec<String>)>) -> BTreeMap<String, Vec<String>>
{
    let mut members: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (group, ids) in plugin_groups.values()
    {
        let entry = members.entry(group.clone()).or_default();
        for id in ids
        {
            if !entry.contains(id)
            {
                entry.push(id.clone());
            }
        }
    }
    return members;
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

/// The mods a constraint pass reads and the edges/reports it writes.
struct ModConfigSources<'a>
{
    enabled: &'a [&'a ProfileModEntry],
    matchable: &'a [MatchableMod],
}

struct ConstraintSink<'a>
{
    constraints: &'a mut Vec<LoadOrderConstraint>,
    reports: &'a mut Vec<ConstraintReport>,
}

fn add_mod_config_constraints(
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
fn constraint_status(before: &str, after: &str) -> &'static str
{
    if before == after
    {
        return LOAD_ORDER_STATUS_SAME_MOD;
    }
    return "";
}

struct ReadmeOrderContext<'a>
{
    entry_id: &'a str,
    orders: &'a [ReadmeOrderEntry],
    matchable: &'a [MatchableMod],
}

struct ReadmeOrderEdges
{
    constraints: Vec<LoadOrderConstraint>,
    reports: Vec<ConstraintReport>,
}

/// Readme ordering entries become solver edges in the direction the author
/// stated: `after` puts the named mod first, `before` puts this mod first.
fn readme_order_edges(context: &ReadmeOrderContext<'_>) -> ReadmeOrderEdges
{
    let mut constraints = Vec::new();
    let mut reports = Vec::new();
    for order in context.orders
    {
        let Some(is_entry_load_after) = readme_order_direction(&order.kind) else {
            continue;
        };
        let matched = match_mods(context.matchable, &order.target);
        let report_id = format!("{}:readme_{}:{}", context.entry_id, order.kind, order.target);
        let reason = format!(
            "{} readme says load {} {}",
            context.entry_id, order.kind, order.target
        );
        if matched.is_empty()
        {
            let oriented = readme_order_pair(context.entry_id, &order.target, is_entry_load_after);
            reports.push(ConstraintReport {
                id: report_id,
                before: oriented.before,
                after: oriented.after,
                source: LOAD_ORDER_CONSTRAINT_README.to_string(),
                reason,
                evidence: order.evidence.clone(),
                status: LOAD_ORDER_STATUS_MISSING.to_string(),
            });
            continue;
        }
        for other in &matched
        {
            let oriented = readme_order_pair(context.entry_id, other, is_entry_load_after);
            let mut constraint_id = report_id.clone();
            constraint_id.push(':');
            constraint_id.push_str(other);
            let constraint = LoadOrderConstraint {
                id: constraint_id,
                before: oriented.before,
                after: oriented.after,
                reason: reason.clone(),
                evidence: order.evidence.clone(),
                source: LOAD_ORDER_CONSTRAINT_README.to_string(),
            };
            let report_for_constraint_value = report_for_constraint(&constraint, if other == context.entry_id {
                LOAD_ORDER_STATUS_SAME_MOD
            } else {
                ""
            });
            reports.push(report_for_constraint_value);
            constraints.push(constraint);
        }
    }
    return ReadmeOrderEdges { constraints, reports };
}

/// Which side of a readme ordering statement the entry takes.
#[derive(Clone, Copy)]
enum RelativeOrder
{
    EntryAfter,
    EntryBefore,
}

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


// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order

    /// Fixture values: the exported load order under judgment is what these name.
    const SAMPLE_TWO: i32 = 2;
    const SAMPLE_THREE: i32 = 3;
    use crate::parsing::{LootGroupRule, LootPluginRule};
    use crate::workspace::external_order::{
        ExternalOrderFormat, ImportOrderOptions, export_profile_order, import_profile_order,
        parse_import_entries,
    };

    fn matchable_mod(values: &[&str]) -> Vec<MatchableMod>
    {
        return values
            .iter()
            .map(|value| MatchableMod {
                id: value.to_string(),
                haystack: normalize_match_text(value),
                active: true,
            })
            .collect();
    }

    #[test]
    fn external_lists_parse_plain_and_mo2_formats()
    {
        let plain = parse_import_entries(
            "first\n# comment\n\n\"second\"\n",
            ExternalOrderFormat::Plain,
        );
        let names: Vec<&str> = plain.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, vec!["first", "second"]);
        assert!(plain.iter().all(|entry| entry.enabled.is_none()));
        let mo2 = parse_import_entries(
            "\u{feff}# This file was automatically generated by Mod Organizer.\r\n\
             +HighPriority\r\n-Skipped\r\n*ForeignMod\r\nLowPriority\r\n",
            ExternalOrderFormat::Mo2,
        );
        let marked: Vec<(&str, Option<bool>)> = mo2
            .iter()
            .map(|entry| (entry.name.as_str(), entry.enabled))
            .collect();
        assert_eq!(
            marked,
            vec![
                ("HighPriority", Some(true)),
                ("Skipped", Some(false)),
                ("ForeignMod", Some(true)),
                ("LowPriority", Some(true)),
            ],
            "MO2's parser: * is an enabled foreign mod, no prefix is enabled, and a BOM does not hide the header"
        );
    }

    #[test]
    fn bethesda_plugin_list_markers_carry_activation()
    {
        let entries = parse_import_entries(
            "# This file was automatically generated\n*Skyrim.esm\nUpdate.esm\nDisabled.esp\n",
            ExternalOrderFormat::Bethesda,
        );
        let marked: Vec<(&str, Option<bool>)> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.enabled))
            .collect();
        assert_eq!(
            marked,
            vec![
                ("Skyrim.esm", Some(true)),
                ("Update.esm", Some(false)),
                ("Disabled.esp", Some(false)),
            ],
            "an unprefixed plugins.txt line is installed but disabled"
        );
    }

    #[test]
    fn exact_id_match_wins_over_substring()
    {
        let mods = matchable_mod(&["rosa", "rosa-project-evolved", "proper-fixes"]);
        assert_eq!(match_mods(&mods, "rosa"), vec!["rosa".to_string()]);
        assert_eq!(
            match_mods(&mods, "proper_fixes"),
            vec!["proper-fixes".to_string()]
        );
        assert_eq!(
            match_mods(&mods, "project"),
            vec!["rosa-project-evolved".to_string()]
        );
        assert!(match_mods(&mods, "absent").is_empty());
    }

    /// The ordering links a fixture rule declares.
    struct LootLinks<'a>
    {
        after: &'a [&'a str],
        before: &'a [&'a str],
        required: &'a [&'a str],
    }

    fn loot_rule(name: &str, links: LootLinks<'_>, group: Option<&str>) -> LootPluginRule
    {
        return LootPluginRule {
            name: name.to_string(),
            after: links.after.iter().map(|value| value.to_string()).collect(),
            before: links.before.iter().map(|value| value.to_string()).collect(),
            required: links.required.iter().map(|value| value.to_string()).collect(),
            group: group.map(|value| value.to_string()),
        };
    }

    fn edge_set(batch: &LootRuleBatch) -> BTreeSet<(String, String)>
    {
        return batch
            .constraints
            .iter()
            .map(|constraint| (constraint.before.clone(), constraint.after.clone()))
            .collect();
    }

    #[test]
    fn loot_rules_become_ordering_edges()
    {
        let rules = LootRules {
            plugins: vec![
                loot_rule("skyui.esp", LootLinks { after: &["skyrim.esm"], before: &["hudmod.esp"], required: &["dawnguard.esm"] }, Some("ui")),
                loot_rule("base.esp", LootLinks { after: &[], before: &[], required: &[] }, Some("base")),
            ],
            groups: vec![LootGroupRule {
                name: "ui".to_string(),
                after: vec!["base".to_string()],
            }],
        };
        let mods = matchable_mod(&[
            "skyrim.esm",
            "dawnguard.esm",
            "hudmod.esp",
            "skyui.esp",
            "base.esp",
        ]);
        let batch = build_loot_constraints(&rules, &mods, "userlist.yaml");
        let edges: BTreeSet<(String, String)> = edge_set(&batch).into_iter().collect();
        let expect = [
            ("skyrim.esm", "skyui.esp"),
            ("dawnguard.esm", "skyui.esp"),
            ("skyui.esp", "hudmod.esp"),
            ("base.esp", "skyui.esp"),
        ];
        assert_eq!(
            edges,
            expect
                .iter()
                .map(|(before, after)| (before.to_string(), after.to_string()))
                .collect()
        );
        assert!(batch.reports.iter().all(|report| report.status.is_empty()));
        assert!(batch.unmatched.is_empty());
    }

    #[test]
    fn loot_rules_report_missing_plugins_without_edges()
    {
        let rules = LootRules {
            plugins: vec![
                loot_rule("absent.esp", LootLinks { after: &["target.esp"], before: &[], required: &[] }, None),
                loot_rule("present.esp", LootLinks { after: &["missing.esp"], before: &[], required: &[] }, None),
            ],
            groups: Vec::new(),
        };
        let mods = matchable_mod(&["present.esp", "target.esp"]);
        let batch = build_loot_constraints(&rules, &mods, "masterlist.yaml");
        assert_eq!(batch.unmatched, vec!["absent.esp".to_string()]);
        assert!(batch.constraints.is_empty());
        assert_eq!(batch.reports.len(), 1);
        assert_eq!(batch.reports[0].status, LOAD_ORDER_STATUS_MISSING);
        assert_eq!(batch.reports[0].source, LOAD_ORDER_CONSTRAINT_LOOT);
    }

    #[test]
    fn loot_default_group_reaches_plugins_without_an_entry()
    {
        let rules = LootRules {
            plugins: vec![loot_rule("base.esp", LootLinks { after: &[], before: &[], required: &[] }, Some("base"))],
            groups: vec![LootGroupRule {
                name: "default".to_string(),
                after: vec!["base".to_string()],
            }],
        };
        let mods = matchable_mod(&["base.esp", "extra.esp"]);
        let batch = build_loot_constraints(&rules, &mods, "userlist.yaml");
        let edges = edge_set(&batch);
        assert!(
            edges.contains(&("base.esp".to_string(), "extra.esp".to_string())),
            "an unlisted plugin belongs to the default group: {edges:?}"
        );
    }

    #[test]
    fn unknown_loot_groups_are_reported()
    {
        let rules = LootRules {
            plugins: vec![loot_rule("base.esp", LootLinks { after: &[], before: &[], required: &[] }, Some("base"))],
            groups: vec![LootGroupRule {
                name: "ui".to_string(),
                after: vec!["base".to_string()],
            }],
        };
        let mods = matchable_mod(&["base.esp"]);
        let batch = build_loot_constraints(&rules, &mods, "userlist.yaml");
        assert!(
            batch.unmatched_groups.contains(&"ui".to_string()),
            "a group defined only elsewhere is named: {:?}",
            batch.unmatched_groups
        );
    }

    #[test]
    fn identical_loot_edges_are_recorded_once()
    {
        let rules = LootRules {
            plugins: vec![
                loot_rule("later.esp", LootLinks { after: &["earlier.esp"], before: &[], required: &[] }, None),
                loot_rule("earlier.esp", LootLinks { after: &[], before: &["later.esp"], required: &[] }, None),
            ],
            groups: Vec::new(),
        };
        let mods = matchable_mod(&["later.esp", "earlier.esp"]);
        let batch = build_loot_constraints(&rules, &mods, "userlist.yaml");
        assert_eq!(batch.constraints.len(), 1);
        assert_eq!(batch.reports.len(), 1);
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
                active: true,
            },
            MatchableMod {
                id: "proper_fixes_for_rosa_evolved".to_string(),
                haystack: normalize_match_text("proper_fixes_for_rosa_evolved modloader/Proper Fixes"),
                active: true,
            },
        ];
        assert_eq!(
            match_mods(&mods, "RoSA Project Evolved"),
            vec!["rosa_evolved_june".to_string()]
        );
        assert_eq!(
            match_mods(&mods, "Proper Fixes"),
            vec!["proper_fixes_for_rosa_evolved".to_string()]
        );
    }

    fn export_entry(id: &str, activation: ProfileModActivation, load_order: i32) -> ProfileModEntry
    {
        return ProfileModEntry {
            id: id.to_string(),
            enabled: activation.is_enabled(),
            load_order,
            config: PathBuf::from(format!("{id}.json")),
            ..Default::default()
        };
    }

    #[test]
    fn an_imported_list_entry_matching_several_mods_is_reported_not_guessed()
    {
        // A list name with no exact id falls back to a substring match. When
        // that matches several mods, the importer silently took the first and
        // gave it the entry's position; it must report the ambiguity instead.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-ambiguous-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "amb".to_string(),
            mods: vec![
                export_entry("skygfx", ProfileModActivation::Enabled, 0),
                export_entry("skygfx_hd", ProfileModActivation::Enabled, 1),
                export_entry("other", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("order.txt");
        fs::write(&list, "sky\nother\n").fixture("write list");

        let imported = import_profile_order(
            &root,
            "amb",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Plain,
                apply_activation: false,
                dry_run: true,
            },
        )
        .fixture("import list");

        assert_eq!(imported.matched, vec!["other".to_string()], "no mod is guessed for `sky`");
        assert!(
            imported.unmatched.iter().any(|name| name.starts_with("sky") && name.contains("ambiguous")),
            "the ambiguous entry is reported: {:?}",
            imported.unmatched
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn applying_the_load_order_keeps_disabled_mods_in_their_slots()
    {
        // The solver orders enabled mods only. Applying its order must not
        // move every disabled mod to the end: re-enabling `z` would then load
        // it after `b`, so `z`'s copies would beat `b`'s, and `z` and `c`
        // would swap.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-apply-disabled-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).expect("create fixture state");
        let profile = ProfileJson {
            name: "keep".to_string(),
            mods: vec![
                export_entry("a", ProfileModActivation::Enabled, 0),
                export_entry("z", ProfileModActivation::Disabled, 1),
                export_entry("b", ProfileModActivation::Enabled, SAMPLE_TWO),
                export_entry("c", ProfileModActivation::Disabled, SAMPLE_THREE),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).expect("write fixture profile");

        apply_load_order(&root, "keep").expect("apply the load order");

        let mut mods = load_profile_for_edit(&root, "keep").expect("read profile").mods;
        mods.sort_by(|left, right| {
            left.load_order
                .cmp(&right.load_order)
                .then_with(|| left.id.cmp(&right.id))
        });
        let ids: Vec<&str> = mods.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids, vec!["a", "z", "b", "c"]);
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn mo2_disabled_entries_keep_their_positions_in_the_order()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-mo2-slots-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "slots".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("middle", ProfileModActivation::Enabled, 1),
                export_entry("high", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "+high\n-middle\n+low\n").fixture("write list");
        let imported = import_profile_order(
            &root,
            "slots",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: false,
                dry_run: false,
            },
        )
        .fixture("import list");
        assert_eq!(
            imported.matched,
            vec![
                "low".to_string(),
                "middle".to_string(),
                "high".to_string()
            ],
            "a disabled middle entry keeps its slot between low and high"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_entry_that_names_a_mod_exactly_keeps_it_from_a_looser_name()
    {
        // `SkyGfx` exists only in MO2 but its name is contained in the
        // profile's `skygfx_hd`, which the list also names exactly further
        // down. The loose match took the mod's slot first, so skygfx_hd moved
        // to the top and beat a mod MO2 ranks above it.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-mo2-exact-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "exact".to_string(),
            mods: vec![
                export_entry("a", ProfileModActivation::Enabled, 0),
                export_entry("skygfx_hd", ProfileModActivation::Enabled, 1),
                export_entry("b", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "-SkyGfx\n+b\n+skygfx_hd\n+a\n").fixture("write list");

        let imported = import_profile_order(
            &root,
            "exact",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: false,
                dry_run: true,
            },
        )
        .fixture("import list");

        assert_eq!(
            imported.matched,
            vec!["a".to_string(), "skygfx_hd".to_string(), "b".to_string()],
            "skygfx_hd keeps the slot its own entry gives it"
        );
        assert!(imported.unmatched.iter().any(|name| name.starts_with("SkyGfx")), "{:?}", imported.unmatched);
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn mo2_separators_become_profile_separators_above_their_anchor()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-separators-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "groups".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("high", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "+high\n+Graphics_separator\n+low\n").fixture("write list");
        let imported = import_profile_order(
            &root,
            "groups",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: false,
                dry_run: false,
            },
        )
        .fixture("import list");
        assert!(imported.unmatched.is_empty(), "{:?}", imported.unmatched);
        let separators = read_separators(&state_directory(&root), "groups");
        assert_eq!(separators.len(), 1);
        assert_eq!(separators[0].name, "Graphics");
        assert_eq!(
            separators[0].position, 1,
            "the divider sits above high in the ascending list"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn an_imported_separator_counts_the_disabled_mods_the_profile_shows()
    {
        // A separator's position is a slot in the profile's whole list,
        // disabled mods included, but it was counted in the list of mods the
        // import reordered: a disabled mod above the anchor moved every
        // separator one row up, over the wrong mod.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-separator-slots-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "groups".to_string(),
            mods: vec![
                export_entry("off", ProfileModActivation::Disabled, 0),
                export_entry("low", ProfileModActivation::Enabled, 1),
                export_entry("high", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("modlist.txt");
        fs::write(&list, "+high\n+Graphics_separator\n+low\n").fixture("write list");

        import_profile_order(
            &root,
            "groups",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Mo2,
                apply_activation: false,
                dry_run: false,
            },
        )
        .fixture("import list");

        let mut shown = load_profile_for_edit(&root, "groups").fixture("read profile").mods;
        shown.sort_by(|left, right| {
            left.load_order
                .cmp(&right.load_order)
                .then_with(|| left.id.cmp(&right.id))
        });
        let separators = read_separators(&state_directory(&root), "groups");
        assert_eq!(separators.len(), 1);
        assert_eq!(
            shown[separators[0].position].id, "high",
            "the divider sits above high in the list the profile shows"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn mo2_export_writes_separators_at_their_display_slots()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-sep-export-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).expect("create fixture state");
        let profile = ProfileJson {
            name: "export-sep".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0),
                export_entry("high", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).expect("write fixture profile");
        write_separators(
            &state_directory(&root),
            "export-sep",
            &[Separator {
                id: "separator-graphics".to_string(),
                name: "Graphics".to_string(),
                position: 1,
            }],
        )
        .expect("write separators");
        let path = root.join("modlist.txt");
        export_profile_order(&root, "export-sep", &path, ExternalOrderFormat::Mo2).expect("export MO2 list");
        assert_eq!(
            fs::read_to_string(&path).expect("read list"),
            "+high\r\n+Graphics_separator\r\n+low"
        );
        fs::remove_dir_all(&root).expect("remove fixture");
    }

    #[test]
    fn bethesda_import_can_disable_an_unstarred_plugin()
    {
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-bethesda-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "plugins".to_string(),
            mods: vec![
                export_entry("keeper", ProfileModActivation::Enabled, 0),
                export_entry("off", ProfileModActivation::Enabled, 1),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let list = root.join("plugins.txt");
        fs::write(&list, "*keeper\noff\n").fixture("write list");
        let imported = import_profile_order(
            &root,
            "plugins",
            &list,
            ImportOrderOptions {
                format: ExternalOrderFormat::Bethesda,
                apply_activation: true,
                dry_run: false,
            },
        )
        .fixture("import list");
        assert_eq!(imported.activated, 0);
        assert_eq!(imported.deactivated, 1);
        let read = load_profile_for_edit(&root, "plugins").fixture("read profile");
        let off = read
            .mods
            .iter()
            .find(|entry| entry.id == "off")
            .fixture("off is present");
        assert!(
            !off.enabled,
            "an unprefixed plugins.txt line disables the plugin"
        );
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn a_rule_naming_a_disabled_mod_does_not_move_a_namesake()
    {
        // `fix` loads after `base` by the user's rule. Disabling `fix` made the
        // rule's exact id match nothing, so the token fell back to matching
        // any enabled mod whose name contains it, and the solve moved
        // `fix_hd` after `base` though no rule names it.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-disabled-namesake-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "namesake".to_string(),
            mods: vec![
                export_entry("fix_hd", ProfileModActivation::Enabled, 0),
                export_entry("base", ProfileModActivation::Enabled, 1),
                export_entry("fix", ProfileModActivation::Disabled, SAMPLE_TWO),
            ],
            load_order_rules: vec![ProfileOrderRule {
                before: "base".to_string(),
                after: "fix".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        let report = plan_load_order(&root, "namesake").fixture("plan order");
        let order: Vec<&str> = report.order.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(order, vec!["fix_hd", "base"], "no rule names fix_hd");
        let rule = report
            .constraints
            .iter()
            .find(|constraint| constraint.source == "user")
            .fixture("the user rule is reported");
        assert_eq!(rule.status, LOAD_ORDER_STATUS_MISSING, "the rule waits for its mod");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }

    #[test]
    fn profile_order_exports_as_mo2_and_plugin_lists()
    {
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-order-export-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&game_root).expect("create fixture state");
        let profile = ProfileJson {
            name: "export".to_string(),
            mods: vec![
                export_entry("low", ProfileModActivation::Enabled, 0), // literal: allow test fixture value is the specimen under judgment
                export_entry("off", ProfileModActivation::Disabled, 1), // literal: allow test fixture value is the specimen under judgment
                export_entry("high", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).expect("write fixture profile");

        let mo2_path = game_root.join("modlist.txt");
        let report = export_profile_order(
            &game_root,
            "export",
            &mo2_path,
            ExternalOrderFormat::Mo2,
        )
            .expect("export MO2 list");
        assert_eq!(report.format, "mo2");
        assert_eq!(report.enabled, SAMPLE_TWO as usize);
        assert_eq!(report.disabled, 1);
        assert_eq!(
            fs::read_to_string(&mo2_path).expect("read MO2 list"),
            "+high\r\n-off\r\n+low"
        );

        let plugins_path = game_root.join("plugins.txt");
        export_profile_order(
            &game_root,
            "export",
            &plugins_path,
            ExternalOrderFormat::Plain,
        )
            .expect("export plugin list");
        assert_eq!(
            fs::read_to_string(&plugins_path).expect("read plugin list"),
            "*low\r\noff\r\n*high",
            "a disabled plugin is exported unprefixed so the activation survives the round trip"
        );
        fs::remove_dir_all(&game_root).expect("remove fixture");
    }

    #[test]
    fn an_exported_order_breaks_ties_the_way_a_run_does()
    {
        // Two mods at the same load_order (a missing load_order reads as 100,
        // as the first mod added is) deploy by id, so the later id wins. The
        // export broke the tie the other way, so MO2 gave the other mod the
        // priority and the order did not come back unchanged.
        let game_root = env::temp_dir().join(format!(
            "sa-mod-manager-order-export-tie-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&game_root).expect("create fixture state");
        let tied = SAMPLE_TWO;
        let profile = ProfileJson {
            name: "tie".to_string(),
            mods: vec![
                export_entry("a", ProfileModActivation::Enabled, tied),
                export_entry("b", ProfileModActivation::Enabled, tied),
            ],
            ..Default::default()
        };
        write_profile_json(&game_root, &profile).expect("write fixture profile");

        let mo2_path = game_root.join("modlist.txt");
        export_profile_order(&game_root, "tie", &mo2_path, ExternalOrderFormat::Mo2).expect("export MO2 list");
        assert_eq!(
            fs::read_to_string(&mo2_path).expect("read MO2 list"),
            "+b\r\n+a",
            "the mod a run lets win is MO2's top priority"
        );
        let plugins_path = game_root.join("plugins.txt");
        export_profile_order(&game_root, "tie", &plugins_path, ExternalOrderFormat::Plain)
            .expect("export plugin list");
        assert_eq!(fs::read_to_string(&plugins_path).expect("read plugin list"), "*a\r\n*b");
        fs::remove_dir_all(&game_root).expect("remove fixture");
    }
    #[test]
    fn a_rule_that_closes_a_cycle_is_refused_and_not_stored()
    {
        // `--rule first second`, `--rule second third`, then `--rule third
        // first`: the last rule was stored before the solve refused it, so
        // every later `load-order` on the profile failed with an
        // unsatisfiable cycle until all of its rules were cleared.
        // `conflict-prefer` stored the same closing rule, after moving the order.
        let root = env::temp_dir().join(format!(
            "sa-mod-manager-order-rule-cycle-{}-{}",
            std::process::id(),
            unix_now()
        ));
        ensure_state(&root).fixture("create fixture state");
        let profile = ProfileJson {
            name: "chain".to_string(),
            mods: vec![
                export_entry("first", ProfileModActivation::Enabled, 0),
                export_entry("second", ProfileModActivation::Enabled, 1),
                export_entry("third", ProfileModActivation::Enabled, SAMPLE_TWO),
            ],
            ..Default::default()
        };
        write_profile_json(&root, &profile).fixture("write fixture profile");
        for (before, after) in [("first", "second"), ("second", "third")]
        {
            crate::workspace::update_profile_order_rules(
                &root,
                "chain",
                crate::workspace::RuleClear::Keep,
                &[(before.to_string(), after.to_string())],
            )
            .fixture("store a rule");
        }

        let closing = crate::workspace::update_profile_order_rules(
            &root,
            "chain",
            crate::workspace::RuleClear::Keep,
            &[("third".to_string(), "first".to_string())],
        );
        let preferred = crate::workspace::prefer_conflict_copy(&root, "chain", "third", "first");

        assert!(closing.is_err(), "the closing rule is refused");
        assert!(preferred.is_err(), "the preference that closes it is refused");
        let stored = load_profile_for_edit(&root, "chain").fixture("read profile");
        assert_eq!(stored.load_order_rules.len(), SAMPLE_TWO as usize, "{:?}", stored.load_order_rules);
        let order: Vec<i32> = stored.mods.iter().map(|entry| entry.load_order).collect();
        assert_eq!(order, vec![0, 1, SAMPLE_TWO], "the refused preference moved nothing");
        let cycle = plan_load_order(&root, "chain").fixture("plan").cycle;
        assert!(cycle.is_empty(), "the stored rules still solve: {cycle:?}");
        fs::remove_dir_all(&root).fixture("remove fixture");
    }
}
