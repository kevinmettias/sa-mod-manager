//! A save policy answers about a file name only once its strategy is resolved.

use super::*;
use crate::prelude::FixtureValue;
use crate::test_support::{remove_fixture_tree, stub_plugin, test_fixture_root};

fn custom_spec() -> SaveSpec
{
    return SaveSpec {
        strategy: Some(SaveStrategy::Custom("seventh-saves".to_string())),
        // Rules beside a custom strategy must not answer in its place.
        suffixes: vec![".sv7".to_string()],
        ..SaveSpec::default()
    };
}

/// What the plugin answering `response` makes of a name the rules would accept.
fn answer_of(response: &str) -> Result<Option<SaveName>, AppError>
{
    let root = test_fixture_root("save-matcher");
    let plugin = stub_plugin(&root, "seventh.saves", &["resolve_saves"], response);
    let spec = SaveSpec { strategy_plugin: Some(plugin), ..custom_spec() };
    let answer =
        SaveMatcher::resolve(&spec).and_then(|matcher| return matcher.recognise(&root, "slot1.sv7"));
    remove_fixture_tree(&root);
    return answer;
}

#[test]
fn a_custom_strategy_answers_through_its_plugin()
{
    let recognised = answer_of(r#"{"matches":true,"slot":4}"#).fixture("the plugin answers");
    assert_eq!(recognised, Some(SaveName { slot: Some(4) }));
    let refused = answer_of(r#"{"matches":false}"#).fixture("the plugin answers");
    assert_eq!(refused, None, "the plugin's answer stands, whatever the rules say");
}

#[test]
fn a_malformed_plugin_answer_is_an_error_not_a_refusal()
{
    for (response, reason) in [
        ("{}", "boolean `matches`"),
        (r#"{"matches":"yes"}"#, "boolean `matches`"),
        (r#"{"matches":true,"slot":"one"}"#, "`slot` must be an unsigned integer"),
        (r#"{"matches":true,"slot":4294967296}"#, "`slot` is out of range"),
    ]
    {
        let error = answer_of(response).expect_err(response).to_string();
        assert!(error.contains(reason), "{error}");
        assert!(error.contains("seventh.saves") && error.contains("seventh-saves"), "{error}");
    }
}

#[test]
fn a_strategy_nothing_implements_is_an_error()
{
    let spec = custom_spec();
    let missing = SaveMatcher::resolve(&spec);
    let error = missing.expect_err("no plugin declares the strategy").to_string();
    assert!(error.contains("seventh-saves"), "{error}");

    let unnamed = SaveSpec { strategy: None, ..custom_spec() };
    assert!(SaveMatcher::resolve(&unnamed).is_err());
}

#[test]
fn declared_rules_recognise_names_and_slots()
{
    let spec = SaveSpec {
        strategy: Some(SaveStrategy::RuleScan),
        suffixes: vec![".sv7".to_string()],
        digit_prefixes: vec!["slot".to_string()],
        digit_prefix_suffixes: vec![("career".to_string(), ".b".to_string())],
        ..SaveSpec::default()
    };
    let matcher = SaveMatcher::resolve(&spec).fixture("the rules resolve");
    let recognise = |name| return matcher.recognise(Path::new("."), name).fixture("rules answer");
    for (name, slot) in [("SLOT12", Some(12)), ("Career3.B", Some(3)), ("any.sv7", None)]
    {
        assert_eq!(recognise(name), Some(SaveName { slot }), "{name}");
    }
    for name in ["slot", "slot1x", "career.b", "notes.txt"]
    {
        assert_eq!(recognise(name), None, "{name}");
    }
}
