//! Tests of planning and applying a profile's order: disabled-mod slots, disabled namesakes and refused cycle-closing rules.

use super::*;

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
