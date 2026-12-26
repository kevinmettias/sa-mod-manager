//! The ModLoader priorities a run and an environment write follow the effective entry order.

use super::strategy_game::{Strategies, StrategyGame};

/// `zeta` first, against the user's own numbers.
const REVERSED: &str = r#"{"order":["zeta","alpha"]}"#;

#[test]
fn loader_priorities_follow_the_load_order_plugin_in_a_run_and_an_environment()
{
    // Each mod has a ModLoader folder of its own, so the copy order decides
    // nothing: ModLoader lets the folder with the higher priority win.
    let game = StrategyGame::new(
        "strategy-loader-priorities",
        Strategies { order: Some(REVERSED), has_loader: true, ..Strategies::default() },
        &serde_json::json!({}),
    );
    let by_run = game.priorities_of_run();
    let alpha = by_run.get("alpha").expect("the run ranks alpha");
    let zeta = by_run.get("zeta").expect("the run ranks zeta");
    assert!(alpha > zeta, "the plugin puts alpha last: {by_run:?}");
    assert_eq!(game.priorities_of_environment(), by_run, "an environment ranks the folders as a run does");
    game.remove();
}

#[test]
fn loader_priorities_follow_the_users_order_without_a_plugin()
{
    let game = StrategyGame::new(
        "strategy-loader-user-order",
        Strategies { has_loader: true, ..Strategies::default() },
        &serde_json::json!({}),
    );
    let by_run = game.priorities_of_run();
    let alpha = by_run.get("alpha").expect("the run ranks alpha");
    let zeta = by_run.get("zeta").expect("the run ranks zeta");
    assert!(zeta > alpha, "zeta has the higher load order: {by_run:?}");
    assert_eq!(game.priorities_of_environment(), by_run, "an environment ranks the folders as a run does");
    game.remove();
}
