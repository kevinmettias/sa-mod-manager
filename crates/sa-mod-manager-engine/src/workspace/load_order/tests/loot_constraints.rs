//! Tests of LOOT plugin and group rules becoming ordering edges and missing-plugin reports.

use crate::parsing::{LootGroupRule, LootPluginRule};
use super::*;

/// The ordering links a fixture rule declares.
pub(super) struct LootLinks<'a>
{
    pub(super) after: &'a [&'a str],
    pub(super) before: &'a [&'a str],
    pub(super) required: &'a [&'a str],
}

pub(super) fn loot_rule(name: &str, links: LootLinks<'_>, group: Option<&str>) -> LootPluginRule
{
    return LootPluginRule {
        name: name.to_string(),
        after: links.after.iter().map(|value| value.to_string()).collect(),
        before: links.before.iter().map(|value| value.to_string()).collect(),
        required: links.required.iter().map(|value| value.to_string()).collect(),
        group: group.map(|value| value.to_string()),
    };
}

pub(super) fn edge_set(batch: &LootRuleBatch) -> BTreeSet<(String, String)>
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
    let [report] = batch.reports.as_slice() else {
        panic!("expected one report, got {}", batch.reports.len());
    };
    assert_eq!(report.status, LOAD_ORDER_STATUS_MISSING);
    assert_eq!(report.source, LOAD_ORDER_CONSTRAINT_LOOT);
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
