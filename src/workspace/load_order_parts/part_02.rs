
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
