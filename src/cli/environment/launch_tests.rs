//! Tests of which saves `environment launch` manages when the game's save
//! strategy fails, and when the game has not saved yet.

use super::launch::resolve_launch_save_set;
use super::{EnvironmentLaunchOptions, EnvironmentLaunchSaveSet, launch_environment_command};
use crate::prelude::*;
use crate::test_support::SaveGame;

fn options(game: &SaveGame, wait: bool) -> EnvironmentLaunchOptions<'_>
{
    return EnvironmentLaunchOptions {
        game_root: &game.root,
        profile: "p",
        json: false,
        shared: false,
        wait,
        save: EnvironmentLaunchSaveSet { explicit: None, new: None, revision: None, roots: &[] },
        from_live: false,
        from_empty: false,
        from_set: None,
        accept_live: false,
        allow_cloud: true,
    };
}

#[test]
fn a_launch_stops_with_the_error_of_a_failing_save_strategy()
{
    let game = SaveGame::install("cli-environment-saves", "{}", "{}");

    for wait in [true, false]
    {
        let error = launch_environment_command(options(&game, wait)).expect_err("the launch is refused").to_string();
        assert!(error.contains("career-saves") && error.contains("`saves` array"), "{error}");
        assert!(!error.contains("--save-root"), "the folder is not what is missing: {error}");
    }
    game.remove();
}

#[test]
fn a_launch_before_the_first_save_goes_on_and_says_so()
{
    let game = SaveGame::install("cli-environment-first", "{}", "{}");
    fs::remove_dir_all(game.live_saves()).fixture("the game has not saved yet");

    let decided = resolve_launch_save_set(&options(&game, true), None).fixture("the launch goes on");

    assert_eq!(decided.selected, None);
    assert!(decided.unmanaged_note.is_some(), "the user is told");
    game.remove();
}
