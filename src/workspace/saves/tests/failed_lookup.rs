//! A save strategy that cannot name the save folder is reported by whoever
//! needs the folder, and no launch plays on saves it was asked to protect.

use super::*;
use crate::model::Severity;
use crate::planning::{PrepareRunOptions, prepare_run};
use crate::prelude::FixtureValue;
use crate::test_support::SaveGame;

const NO_SAVES: &str = r#"{"saves":[],"matches":false}"#;

fn assert_names_the_strategy(text: &str)
{
    assert!(text.contains("career-saves") && text.contains("`saves` array"), "{text}");
}

fn policy_of(game: &SaveGame) -> ResolvedSavePolicy
{
    return resolve_save_policy(&game.root, "p", &SavePolicyOverrides::default());
}

#[test]
fn the_policy_carries_why_the_save_folder_was_not_found()
{
    let game = SaveGame::install("lookup-carried", "{}", "{}");

    let policy = policy_of(&game);

    assert_names_the_strategy(&policy.save_root.folder().expect_err("not `no folder`").to_string());
    assert_names_the_strategy(&policy.required_save_root().expect_err("no folder").to_string());
    let error = snapshot_saves(&game.root, "p", &policy, "manual").expect_err("not `nothing to save`");
    assert_names_the_strategy(&error.to_string());
    game.remove();
}

#[test]
fn a_game_without_a_save_folder_yet_has_none_and_still_runs()
{
    let game = SaveGame::install("lookup-missing", "{}", NO_SAVES);
    fs::remove_dir_all(game.live_saves()).fixture("the game has not saved yet");
    game.add_mod("mod", &["other.txt"]);
    let policy = policy_of(&game);
    assert_eq!(policy.save_root, SaveRootLookup::Missing);

    let options = PrepareRunOptions { save_policy: Some(policy), ..PrepareRunOptions::default() };
    prepare_run(&game.root, "p", options).fixture("the run is prepared");

    assert_eq!(game.deployed(), ["other.txt"]);
    game.remove();
}

#[test]
fn a_run_that_keeps_a_copy_of_the_saves_stops_before_it_copies_a_mod()
{
    // The plugin names files, so only the save folder lookup fails.
    let game = SaveGame::install("lookup-run", "{}", r#"{"matches":false}"#);
    game.add_mod("mod", &["other.txt"]);
    let options = |mode| {
        let overrides = SavePolicyOverrides { mode: Some(mode), ..SavePolicyOverrides::default() };
        let save_policy = Some(resolve_save_policy(&game.root, "p", &overrides));
        return PrepareRunOptions { save_policy, ..PrepareRunOptions::default() };
    };

    let error = prepare_run(&game.root, "p", options(SaveBackupMode::Snapshot)).expect_err("refused");
    assert_names_the_strategy(&error.to_string());
    assert_eq!(game.deployed(), Vec::<String>::new());

    prepare_run(&game.root, "p", options(SaveBackupMode::Off)).fixture("asked to leave the saves alone");
    assert_eq!(game.deployed(), ["other.txt"]);
    game.remove();
}

#[cfg(windows)]
#[test]
fn a_vfs_launch_that_manages_saves_stops_with_the_strategys_error()
{
    let game = SaveGame::install("lookup-vfs", "{}", r#"{"matches":false}"#);
    let options = crate::workspace::VfsLaunchOptions {
        accept_live: false,
        allow_cloud: false,
        verify: false,
        allow_existing_writes: true,
        manage_saves: true,
        save_set: None,
        force: ForceMode::Unforced,
    };

    let refused = crate::workspace::launch_profile_via_vfs(&game.root, "p", options);

    assert_names_the_strategy(&refused.err().map_or_else(String::new, |error| return error.to_string()));
    game.remove();
}

#[test]
fn the_doctor_warns_about_saves_the_strategy_cannot_list()
{
    let game = SaveGame::install("lookup-doctor", "{}", "{}");
    let finding = |id: &str| {
        let report = crate::workspace::collect_doctor_report(&game.root).fixture("the report");
        return report.findings.into_iter().find(|finding| return finding.id == id);
    };

    let lookup = finding("saves.lookup-failed").fixture("the failed lookup is reported");
    assert_eq!(lookup.severity, Severity::Warning);
    assert_names_the_strategy(&lookup.detail);

    // With the folder configured, listing the saves in it is what fails.
    let overrides = SavePolicyOverrides { save_root: Some(game.live_saves()), ..SavePolicyOverrides::default() };
    set_profile_save_policy(&game.root, "p", &overrides).fixture("configure the folder");
    let listing = finding("saves.unreadable").fixture("the failed listing is reported");
    assert_eq!(listing.severity, Severity::Warning);
    assert_names_the_strategy(&listing.detail);
    game.remove();
}
