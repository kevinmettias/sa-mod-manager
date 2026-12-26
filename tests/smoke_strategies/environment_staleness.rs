//! A built environment is stale once the strategies that decided it change.

use serde_json::Value;
use super::strategy_game::{Strategies, StrategyGame};

const USERS_ORDER: &str = r#"{"order":["alpha","zeta"]}"#;
const REVERSED: &str = r#"{"order":["zeta","alpha"]}"#;

fn is_stale(game: &StrategyGame) -> bool
{
    let status = game.report(&["environment", "status"]);
    assert_eq!(status.pointer("/built"), Some(&Value::from(true)), "{status}");
    return status.pointer("/stale").and_then(Value::as_bool).expect("a staleness verdict");
}

#[test]
fn an_environment_is_stale_once_its_strategies_or_their_modules_change()
{
    let ordered = Strategies { order: Some(USERS_ORDER), ..Strategies::default() };
    let game = StrategyGame::new("strategy-staleness", ordered, &serde_json::json!({}));
    assert_eq!(game.deployed_by_environment(), "from zeta");
    assert!(!is_stale(&game), "nothing changed since the build");

    // The same package id and version with another module: only its content
    // tells that the answer may be another.
    game.write_package(Strategies { order: Some(REVERSED), ..ordered });
    assert!(is_stale(&game), "the load-order plugin's module changed");
    assert_eq!(game.deployed_by_environment(), "from alpha");
    assert!(!is_stale(&game), "the rebuild records the new module");

    game.write_package(Strategies { order: Some(REVERSED), conflicts: Some(r#"{"decisions":[]}"#), ..ordered });
    assert!(is_stale(&game), "another conflict strategy is selected");
    game.deployed_by_environment();
    assert!(!is_stale(&game));

    game.write_package(Strategies::default());
    assert!(is_stale(&game), "the built-in strategies are selected again");
    game.remove();
}
