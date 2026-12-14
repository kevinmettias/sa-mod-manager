//! LOOT plugin and group rules translated into ordering constraints between enabled mods.

use crate::parsing::LootGroupRule;
use crate::planning::LoadOrderConstraint;
use super::{ConstraintReport, Oriented, MatchableMod, BTreeSet, match_mods, LOAD_ORDER_STATUS_MISSING, report_for_constraint, BTreeMap, LootRules, normalize_match_text};

pub(super) const LOAD_ORDER_CONSTRAINT_LOOT: &str = "loot";

/// LOOT assigns every plugin to its `default` group unless a rule names one.
pub(super) const LOOT_DEFAULT_GROUP: &str = "default";

pub(super) struct LootRuleBatch
{
    pub(super) constraints: Vec<LoadOrderConstraint>,
    pub(super) reports: Vec<ConstraintReport>,
    pub(super) unmatched: Vec<String>,
    /// Group names a `groups:` rule references but no plugin entry assigns,
    /// so a masterlist group defined elsewhere is visible rather than ignored.
    pub(super) unmatched_groups: Vec<String>,
}

/// LOOT rule vocabulary translated into solver terms: `after` and `req` make
/// the target load first; `before` makes the subject load first.
#[derive(Clone, Copy)]
pub(super) enum LootRelation
{
    After,
    Before,
    Required,
}

impl LootRelation
{
    pub(super) fn label(self) -> &'static str
    {
        return match self
        {
            Self::After => "after",
            Self::Before => "before",
            Self::Required => "required",
        };
    }

    /// `(before, after)` for this relation between a target and its subject.
    pub(super) fn orient(self, target: &str, subject: &str) -> Oriented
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
pub(super) struct LootRuleRef<'a>
{
    pub(super) subject: &'a str,
    pub(super) relation: LootRelation,
    pub(super) target: &'a str,
}

pub(super) struct LootEdges<'a>
{
    pub(super) matchable: &'a [MatchableMod],
    pub(super) evidence: &'a str,
    pub(super) constraints: Vec<LoadOrderConstraint>,
    pub(super) reports: Vec<ConstraintReport>,
    pub(super) unmatched: Vec<String>,
    pub(super) unmatched_groups: Vec<String>,
    pub(super) seen_edges: BTreeSet<(String, String)>,
}

impl<'a> LootEdges<'a>
{
    pub(super) fn into_batch(self) -> LootRuleBatch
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
    pub(super) fn add_rule(&mut self, subject: &str, relation: LootRelation, target: &str)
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

    pub(super) fn push_missing(&mut self, subject: &str, relation: LootRelation, target: &str)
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

    pub(super) fn push_edge(&mut self, rule: LootRuleRef<'_>, edge: Oriented)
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

    pub(super) fn add_group_rules(&mut self, rules: &[LootGroupRule], members: &BTreeMap<String, Vec<String>>)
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

    pub(super) fn push_unmatched_group(&mut self, group: &str)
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

    pub(super) fn push_group_edges(&mut self, names: (&str, &str), members: (&[String], &[String]))
    {
        for before_id in members.0
        {
            for after_id in members.1
            {
                self.push_group_edge(names, (before_id, after_id));
            }
        }
    }

    pub(super) fn push_group_edge(&mut self, names: (&str, &str), ids: (&str, &str))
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

    pub(super) fn new(matchable: &'a [MatchableMod], evidence: &'a str) -> Self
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
pub(super) fn build_loot_constraints(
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
pub(super) fn group_members(plugin_groups: &BTreeMap<String, (String, Vec<String>)>) -> BTreeMap<String, Vec<String>>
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
