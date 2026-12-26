//! What a VFS launch does with the answers of a package's deployment plugin and with a plan another plugin refuses.

use std::path::PathBuf;
use serde_json::{Value, json};
use super::strategy_game::{SHARED_TARGET, Strategies, StrategyGame};

fn deploying(answer: &str) -> Strategies<'_>
{
    return Strategies { deployment: Some(answer), ..Strategies::default() };
}

/// What a refused launch says. It is refused before any provider is looked
/// for, so the test needs none.
fn refused_launch(fixture: &StrategyGame) -> String
{
    return fixture.refusal(&["vfs", "launch", "--shared", "--allow-existing-writes"]);
}

/// The game's data folder, which no launch writes into.
fn data_files(fixture: &StrategyGame) -> Vec<PathBuf>
{
    return std::fs::read_dir(fixture.root.join("data"))
        .expect("read the data folder")
        .map(|entry| return entry.expect("read an entry").path())
        .collect();
}

#[test]
fn a_file_the_deployment_plugin_skips_is_left_out_of_the_mounts_with_a_note()
{
    let fixture = StrategyGame::new("strategy-mount-skip", deploying(r#"{"action":"skip"}"#), &json!({}));

    let plan = fixture.report(&["vfs", "plan"]);

    assert_eq!(plan.pointer("/mounts"), Some(&json!([])), "{plan}");
    assert_eq!(plan.pointer("/files"), Some(&json!([])), "{plan}");
    let notes = plan.pointer("/notes").and_then(Value::as_array).expect("the plan has notes");
    let names_the_file = |note: &Value| return note.as_str().is_some_and(|note| return note.contains(SHARED_TARGET));
    assert!(notes.iter().any(names_the_file), "{plan}");
    fixture.remove();
}

#[test]
fn a_deployment_plugin_that_fails_stops_the_launch_and_the_plan()
{
    // A failure read as `copy` would mount files the package never placed.
    let fixture = StrategyGame::new("strategy-mount-failure", deploying(r#"{"action":"teleport"}"#), &json!({}));

    for refusal in [refused_launch(&fixture), fixture.refusal(&["vfs", "plan"])]
    {
        assert!(refusal.contains("teleport"), "{refusal}");
    }

    assert_eq!(data_files(&fixture), Vec::<PathBuf>::new());
    fixture.remove();
}

#[test]
fn a_file_for_an_archive_the_game_lacks_stops_the_launch_and_names_both()
{
    let answer = r#"{"action":"archive-replace","archive":"data/none.img","entry":"shared.cfg"}"#;
    let fixture = StrategyGame::new("strategy-mount-no-archive", deploying(answer), &json!({}));

    let refusal = refused_launch(&fixture);

    assert!(refusal.contains(SHARED_TARGET) && refusal.contains("data/none.img"), "{refusal}");
    fixture.remove();
}

#[test]
fn a_plan_the_package_refuses_stops_a_vfs_launch_as_it_stops_a_run()
{
    let verdict = r#"{"accepted":false,"reason":"too many wheels"}"#;
    let strategies = Strategies { verdict: Some(verdict), ..Strategies::default() };
    let fixture = StrategyGame::new("strategy-mount-verdict", strategies, &json!({}));

    for refusal in [refused_launch(&fixture), fixture.refusal(&["prepare-run"])]
    {
        assert!(refusal.contains("too many wheels"), "{refusal}");
    }

    assert_eq!(data_files(&fixture), Vec::<PathBuf>::new());
    fixture.remove();
}
