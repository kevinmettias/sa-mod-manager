//! Tests for the answers a conflict plugin may give, and that a stored rule outranks them.

use crate::model::StrategyId;
use crate::prelude::fs;
use crate::test_support::{stub_plugin, test_fixture_root};
use crate::workspace::ProfileConflict;
use super::super::conflict_decisions::decide_with_plugin;

fn shared(target: &str, winner_override: Option<&str>) -> ProfileConflict
{
    return ProfileConflict {
        target: target.to_string(),
        providers: vec!["a".to_string(), "b".to_string()],
        winner: "b".to_string(),
        winner_override: winner_override.map(str::to_string),
        decided_by: None,
        protected: None,
        documentation: false,
        mergeable: false,
    };
}

#[test]
fn a_conflict_plugin_decides_only_targets_no_stored_rule_decides()
{
    let root = test_fixture_root("authority-conflict-answer");
    let plugin = stub_plugin(
        &root,
        "seventh.conflicts",
        &["resolve_conflicts"],
        r#"{"decisions":[{"target":"data/Handling.cfg","winner":"a","mergeable":true},{"target":"data/fixed.cfg","winner":"a","mergeable":true}]}"#,
    );
    let strategy_id = StrategyId::parse("seventh-conflicts").expect("valid strategy id");
    let conflicts = [shared("data/Handling.cfg", None), shared("data/fixed.cfg", Some("b"))];
    let decisions = decide_with_plugin(&plugin, &root, &strategy_id, &conflicts).expect("the plugin decides");
    let winners: Vec<(&str, &str)> = decisions
        .winners
        .iter()
        .map(|(target, winner)| return (target.as_str(), winner.as_str()))
        .collect();
    assert_eq!(winners, vec![("data/handling.cfg", "a")]);
    assert_eq!(decisions.mergeable.get("data/Handling.cfg"), Some(&true));
    assert_eq!(decisions.mergeable.get("data/fixed.cfg"), Some(&true));
    fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn a_malformed_conflict_answer_is_refused()
{
    let root = test_fixture_root("authority-conflict-malformed");
    let strategy_id = StrategyId::parse("seventh-conflicts").expect("valid strategy id");
    for (name, answer, reason) in [
        ("absent", r#"{}"#, "no conflict `decisions` list"),
        ("not-an-object", r#"{"decisions":["data/x.cfg"]}"#, "must be an object"),
        ("no-target", r#"{"decisions":[{"winner":"a"}]}"#, "missing `target`"),
        ("unknown-target", r#"{"decisions":[{"target":"data/y.cfg","winner":"a"}]}"#, "unknown conflict target"),
        ("not-a-provider", r#"{"decisions":[{"target":"data/x.cfg","winner":"c"}]}"#, "not one of its providers"),
        ("winner-type", r#"{"decisions":[{"target":"data/x.cfg","winner":1}]}"#, "must be a string"),
        ("mergeable-type", r#"{"decisions":[{"target":"data/x.cfg","mergeable":"yes"}]}"#, "must be a boolean"),
        (
            "twice",
            r#"{"decisions":[{"target":"data/x.cfg","winner":"a"},{"target":"data/x.cfg","winner":"b"}]}"#,
            "more than once",
        ),
    ]
    {
        let plugin = stub_plugin(&root.join(name), "seventh.conflicts", &["resolve_conflicts"], answer);
        let error = decide_with_plugin(&plugin, &root, &strategy_id, &[shared("data/x.cfg", None)])
            .expect_err("a malformed answer is refused")
            .to_string();
        assert!(error.contains(reason), "{name}: {error}");
    }
    fs::remove_dir_all(&root).expect("remove fixture root");
}
