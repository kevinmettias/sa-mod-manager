//! Tests that a load-order plugin's answer is applied only when it is an exact permutation.

use crate::model::StrategyId;
use crate::prelude::{PathBuf, ProfileModEntry, fs};
use crate::test_support::{stub_plugin, test_fixture_root};
use super::super::entry_order::order_with_plugin;

const EARLIER: i32 = 10;
const LATER: i32 = 20;

fn mod_entry(id: &str, load_order: i32) -> ProfileModEntry
{
    let mut entry = ProfileModEntry::default();
    entry.id = id.to_string();
    entry.enabled = true;
    entry.load_order = load_order;
    entry.config = PathBuf::from(format!("{id}/mod.json"));
    return entry;
}

#[test]
fn a_load_order_plugin_orders_the_entries()
{
    let root = test_fixture_root("authority-order-answer");
    let plugin = stub_plugin(&root, "seventh.load-order", &["resolve_load_order"], "{\"order\":[\"zeta\",\"alpha\"]}");
    let strategy_id = StrategyId::parse("seventh-order").expect("valid strategy id");
    let mut enabled = vec![mod_entry("alpha", EARLIER), mod_entry("zeta", LATER)];
    order_with_plugin(&plugin, &root, &strategy_id, &mut enabled).expect("the plugin's order applies");
    let ids: Vec<&str> = enabled.iter().map(|entry| return entry.id.as_str()).collect();
    assert_eq!(ids, vec!["zeta", "alpha"]);
    fs::remove_dir_all(&root).expect("remove fixture root");
}

#[test]
fn an_order_that_is_not_a_permutation_of_the_entries_is_refused()
{
    let root = test_fixture_root("authority-order-malformed");
    let strategy_id = StrategyId::parse("seventh-order").expect("valid strategy id");
    for (name, answer, reason) in [
        ("duplicate", r#"{"order":["zeta","zeta"]}"#, "exact permutation"),
        ("missing", r#"{"order":["zeta"]}"#, "exact permutation"),
        ("extra", r#"{"order":["zeta","alpha","other"]}"#, "exact permutation"),
        ("repeated", r#"{"order":["zeta","alpha","zeta"]}"#, "exact permutation"),
        ("unknown", r#"{"order":["zeta","other"]}"#, "exact permutation"),
        ("number", r#"{"order":["zeta",1]}"#, "must contain strings"),
        ("absent", r#"{}"#, "no load-order `order` list"),
    ]
    {
        let plugin = stub_plugin(&root.join(name), "seventh.load-order", &["resolve_load_order"], answer);
        let mut enabled = vec![mod_entry("alpha", EARLIER), mod_entry("zeta", LATER)];
        let error = order_with_plugin(&plugin, &root, &strategy_id, &mut enabled)
            .expect_err("a malformed order is refused")
            .to_string();
        assert!(error.contains(reason), "{name}: {error}");
        let ids: Vec<&str> = enabled.iter().map(|entry| return entry.id.as_str()).collect();
        assert_eq!(ids, vec!["alpha", "zeta"], "{name}: a refused answer moves nothing");
    }
    fs::remove_dir_all(&root).expect("remove fixture root");
}
