//! The entry order every deployment path follows: a load-order plugin's, or the user's own.

use std::fs;
use serde_json::Value;
use super::harness::{run, temp_root, write_mod_config};
use super::strategy_game::{Strategies, StrategyGame};

/// `zeta` first, so `alpha` is copied last and its file lands.
const REVERSED: &str = r#"{"order":["zeta","alpha"]}"#;

#[test]
fn a_load_order_plugin_orders_every_deployment_path()
{
    let game = StrategyGame::new(
        "strategy-order-applies",
        Strategies { order: Some(REVERSED), ..Strategies::default() },
        &serde_json::json!({}),
    );
    game.assert_winner_everywhere("alpha");
    assert_eq!(ids_in_current_order(&game.report(&["load-order"])), ["zeta", "alpha"], "order planner");
    game.remove();
}

#[test]
fn a_malformed_load_order_answer_refuses_every_deployment_path()
{
    let game = StrategyGame::new(
        "strategy-order-malformed",
        Strategies { order: Some(r#"{"order":["zeta","zeta"]}"#), ..Strategies::default() },
        &serde_json::json!({}),
    );
    game.assert_refused_everywhere("exact permutation");
    for command in [&["conflicts"][..], &["load-order"][..]]
    {
        let printed = game.refusal(command);
        assert!(printed.contains("exact permutation"), "{command:?}: {printed}");
    }
    game.remove();
}

#[test]
fn an_alphabetical_game_deploys_and_plans_the_users_order()
{
    // The planner sorted an `alphabetical` game by id while a run used the
    // user's numbers, so `load-order` described an order no run deployed.
    let root = temp_root("strategy-alphabetical");
    fs::write(root.join("GTAIV.exe"), b"exe").expect("write exe");
    let game = root.display().to_string();
    run(&root, &["init", "--game", &game]);
    let mut entries = Vec::new();
    for (id, load_order) in [("zeta", 100), ("alpha", 200), ("beta", 200)]
    {
        let source = root.join("sources").join(id);
        fs::create_dir_all(source.join("payload")).expect("create source");
        fs::write(source.join("payload").join("Shared.ini"), format!("from {id}")).expect("write payload");
        write_mod_config(&root, id, &source, "plugins", "asi");
        let config = root.join(".sa-mod-manager").join("mods").join(id).join("mod.json");
        entries.push(serde_json::json!({
            "id": id,
            "enabled": true,
            "load_order": load_order,
            "config": config.display().to_string(),
        }));
    }
    let profile = serde_json::json!({"version": 1, "name": "ordered", "game_root": game, "mods": entries});
    let path = root.join(".sa-mod-manager").join("profiles").join("ordered.json");
    fs::write(path, serde_json::to_string_pretty(&profile).expect("serialize profile")).expect("write profile");

    let output = run(&root, &["load-order", "ordered", "--game", &game, "--json"]);
    let plan: Value = serde_json::from_slice(&output.stdout).expect("parse the load-order plan");
    assert_eq!(ids_in_current_order(&plan), ["zeta", "alpha", "beta"], "equal numbers go by id");
    run(&root, &["prepare-run", "ordered", "--game", &game]);
    let deployed = fs::read_to_string(root.join("plugins").join("Shared.ini")).expect("the run deploys the file");
    assert_eq!(deployed, "from beta", "the last entry of that same order wins");
    fs::remove_dir_all(&root).expect("remove fixture");
}

/// The planner's entries as they are deployed today.
fn ids_in_current_order(plan: &Value) -> Vec<String>
{
    let mut entries: Vec<(i64, String)> = plan
        .pointer("/order")
        .and_then(Value::as_array)
        .expect("order rows")
        .iter()
        .map(|entry| {
            let position = entry.pointer("/current_order").and_then(Value::as_i64).expect("current position");
            let id = entry.pointer("/id").and_then(Value::as_str).expect("entry id");
            return (position, id.to_string());
        })
        .collect();
    entries.sort();
    return entries.into_iter().map(|(_, id)| return id).collect();
}
