//! A strategy is looked up in the package that selects it, so two games may use
//! one id for plugins of their own.

use crate::capabilities::package_store::{PackageOutcome, platform_packages};
use super::*;
use crate::game::GameContext;
use crate::prelude::FixtureValue;
use crate::test_support::{AddedPackages, StubGame, remove_fixture_tree, test_fixture_root};

const SAVES: &str = "[saves]\nstrategy = \"own-saves\"\n";
const CONFLICTS: &str = "[conflicts]\nstrategy = \"own-conflicts\"\n";
const OPERATIONS: &[&str] = &["resolve_saves", "resolve_conflicts"];

/// Declarations of both strategies, each run by the plugin of the package `id`.
fn strategies_of(id: &str) -> String
{
    return ["saves", "conflicts"]
        .map(|concern| {
            return format!(
                "[[strategy]]\nid = \"own-{concern}\"\nconcern = \"{concern}\"\nplugin = \"{id}.stub\"\n"
            );
        })
        .concat();
}

/// A package whose plugin gives every request `answer`.
fn package<'a>(id: &'a str, answer: &'a str, capabilities: &'a [(&'a str, &'a str)]) -> StubGame<'a>
{
    return StubGame {
        id,
        operations: OPERATIONS,
        needle: "",
        accepted: answer,
        refused: answer,
        capabilities,
    };
}

/// The slot the game at `root` reads from a file name, asked as the save lists do.
fn slot_of(root: &Path) -> Option<u32>
{
    let context = GameContext::resolve(root);
    let matcher =
        context.save_matcher().fixture("the strategy resolves").fixture("the game has save rules");
    let name = matcher.recognise(root, "any.bin").fixture("the plugin answers");
    return name.and_then(|name| return name.slot);
}

fn conflict_plugin_of(root: &Path) -> Option<String>
{
    let id = StrategyId::parse("own-conflicts").fixture("a strategy id");
    return GameContext::resolve(root)
        .strategy_plugin(StrategyConcern::Conflicts, &id)
        .map(|plugin| return plugin.id.as_str().to_string());
}

/// Why the loaded packages refuse the package `id`, or `None` when they do not.
fn refusal_of(id: &str) -> Option<String>
{
    let packages = platform_packages().fixture("the loaded packages");
    let record = packages.records().iter().find(|record| return record.id == id).fixture("the package");
    return match &record.outcome
    {
        PackageOutcome::Rejected { reason } => Some(reason.clone()),
        _ => None,
    };
}

#[test]
fn two_games_that_use_one_strategy_id_each_run_their_own_plugin()
{
    let fixture = test_fixture_root("strategy-two-games");
    let packages = fixture.join("packages");
    for (id, answer) in
        [("alpha-game", r#"{"matches":true,"slot":1}"#), ("beta-game", r#"{"matches":true,"slot":2}"#)]
    {
        let strategies = strategies_of(id);
        let capabilities = [("saves", SAVES), ("conflicts", CONFLICTS), ("strategies", strategies.as_str())];
        let game = package(id, answer, &capabilities);
        game.write(&packages);
        game.install(&fixture.join(id));
    }
    let loaded = AddedPackages::load(&packages);

    assert_eq!(refusal_of("alpha-game"), None);
    assert_eq!(refusal_of("beta-game"), None);
    assert_eq!(slot_of(&fixture.join("alpha-game")), Some(1));
    assert_eq!(slot_of(&fixture.join("beta-game")), Some(2));
    assert_eq!(conflict_plugin_of(&fixture.join("alpha-game")).as_deref(), Some("alpha-game.stub"));
    assert_eq!(conflict_plugin_of(&fixture.join("beta-game")).as_deref(), Some("beta-game.stub"));
    drop(loaded);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_game_runs_the_strategy_and_the_save_rules_it_takes_from_a_dependency()
{
    let fixture = test_fixture_root("strategy-inherited");
    let packages = fixture.join("packages");
    let strategies = strategies_of("shared-strategies");
    let capabilities = [("saves", SAVES), ("strategies", strategies.as_str())];
    package("shared-strategies", r#"{"matches":true,"slot":3}"#, &capabilities).write_shared(&packages);
    let conflicts = [("conflicts", CONFLICTS)];
    let game = package("gamma-game", "{}", &conflicts);
    game.write_depending_on(&packages, &["shared-strategies"]);
    game.install(&fixture.join("gamma-game"));
    let loaded = AddedPackages::load(&packages);

    assert_eq!(refusal_of("gamma-game"), None);
    assert_eq!(slot_of(&fixture.join("gamma-game")), Some(3), "the dependency's plugin answers");
    assert_eq!(
        conflict_plugin_of(&fixture.join("gamma-game")).as_deref(),
        Some("shared-strategies.stub")
    );
    drop(loaded);
    remove_fixture_tree(&fixture);
}

#[test]
fn a_game_that_takes_one_id_from_two_packages_has_to_choose()
{
    let fixture = test_fixture_root("strategy-two-sources");
    let packages = fixture.join("packages");
    let sources = ["left-strategies", "right-strategies"];
    for id in sources
    {
        let strategies = strategies_of(id);
        package(id, "{}", &[("strategies", strategies.as_str())]).write_shared(&packages);
    }
    package("undecided-game", "{}", &[]).write_depending_on(&packages, &sources);
    let own = strategies_of("decided-game");
    package("decided-game", "{}", &[("strategies", own.as_str())]).write_depending_on(&packages, &sources);
    let loaded = AddedPackages::load(&packages);

    let reason = refusal_of("undecided-game").fixture("either plugin could be meant");
    for part in ["own-saves", "left-strategies", "right-strategies"]
    {
        assert!(reason.contains(part), "{part} is named: {reason}");
    }
    for id in ["left-strategies", "right-strategies", "decided-game"]
    {
        assert_eq!(refusal_of(id), None, "{id}");
    }
    drop(loaded);
    remove_fixture_tree(&fixture);
}
