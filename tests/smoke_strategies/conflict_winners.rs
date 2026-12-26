//! Who wins a shared file: the user's stored rule, then the conflict plugin, then load order.

use serde_json::Value;
use super::strategy_game::{Strategies, StrategyGame, PROFILE};

/// `alpha` wins, against the load order.
const ALPHA_WINS: &str = r#"{"decisions":[{"target":"data/shared.cfg","winner":"alpha"}]}"#;

#[test]
fn a_conflict_plugin_decides_what_every_deployment_path_places()
{
    let game = StrategyGame::new(
        "strategy-conflict-applies",
        Strategies { conflicts: Some(ALPHA_WINS), ..Strategies::default() },
        &serde_json::json!({}),
    );
    game.assert_winner_everywhere("alpha");
    let conflict = game.reported_conflict();
    assert_eq!(conflict.pointer("/decided_by"), Some(&Value::from("seventh-conflicts")), "{conflict}");
    assert_eq!(conflict.pointer("/winner_override"), None, "{conflict}");
    game.remove();
}

#[test]
fn a_target_the_conflict_plugin_leaves_out_goes_by_load_order()
{
    let game = StrategyGame::new(
        "strategy-conflict-silent",
        Strategies { conflicts: Some(r#"{"decisions":[]}"#), ..Strategies::default() },
        &serde_json::json!({}),
    );
    game.assert_winner_everywhere("zeta");
    assert_eq!(game.reported_conflict().pointer("/decided_by"), None);
    game.remove();
}

#[test]
fn a_stored_winner_beats_the_conflict_plugin()
{
    // The rule is a pattern and the plugin names the exact file: the more
    // specific of the two is still not the user's.
    let game = StrategyGame::new(
        "strategy-conflict-overridden",
        Strategies { conflicts: Some(ALPHA_WINS), ..Strategies::default() },
        &serde_json::json!({"data/*.cfg": "zeta"}),
    );
    game.assert_winner_everywhere("zeta");
    let conflict = game.reported_conflict();
    assert_eq!(conflict.pointer("/winner_override"), Some(&Value::from("zeta")), "{conflict}");
    assert_eq!(conflict.pointer("/decided_by"), None, "{conflict}");
    game.remove();
}

#[test]
fn preferring_a_copy_the_plugin_overrules_says_who_still_wins()
{
    let game = StrategyGame::new(
        "strategy-conflict-prefer",
        Strategies { conflicts: Some(ALPHA_WINS), ..Strategies::default() },
        &serde_json::json!({}),
    );
    let root = game.root.display().to_string();
    let output = game.run(&["conflict-prefer", PROFILE, "alpha", "zeta", "--game", &root]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("data/shared.cfg comes from alpha"), "{text}");
    assert!(text.contains("seventh-conflicts"), "the reason: {text}");
    assert!(text.contains(&format!("profile-winner {PROFILE} <file> zeta")), "the way to change it: {text}");
    assert!(!text.contains("zeta's copies win"), "{text}");
    game.assert_winner_everywhere("alpha");
    game.remove();
}

#[test]
fn a_stored_winner_that_provides_nothing_leaves_the_file_to_the_plugin()
{
    let game = StrategyGame::new(
        "strategy-conflict-idle-rule",
        Strategies { conflicts: Some(ALPHA_WINS), ..Strategies::default() },
        &serde_json::json!({"data/*.cfg": "removed-mod"}),
    );
    game.assert_winner_everywhere("alpha");
    game.remove();
}

#[test]
fn a_malformed_conflict_answer_refuses_every_deployment_path()
{
    let game = StrategyGame::new(
        "strategy-conflict-malformed",
        Strategies {
            conflicts: Some(r#"{"decisions":[{"target":"data/shared.cfg","winner":"stranger"}]}"#),
            ..Strategies::default()
        },
        &serde_json::json!({}),
    );
    game.assert_refused_everywhere("not one of its providers");
    let printed = game.refusal(&["conflicts"]);
    assert!(printed.contains("not one of its providers"), "{printed}");
    game.remove();
}
