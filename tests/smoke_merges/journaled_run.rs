//! `prepare-run` writes merged bytes, and `cleanup-run` puts the game back.

use std::fs;
use super::fixture::{
    ADDED, ARCHIVE, FIRST_BYTES, JOINED_BYTES, MergeAnswer, MergeFixture, SECOND_BYTES, SHARED, STOCK_BYTES,
    archive_with, profile_entries,
};
use crate::harness::write_zip;

#[test]
fn a_run_deploys_the_merge_and_cleanup_restores_the_exact_bytes()
{
    let fixture = MergeFixture::new("merge-run", &[("merge-game.joiner", MergeAnswer::Joined)]);

    fixture.succeed(&["prepare-run", "default"]);

    assert_eq!(fixture.game_file(SHARED), JOINED_BYTES, "the merge replaces the winning copy");
    assert_eq!(fixture.game_file(ADDED), JOINED_BYTES, "the merge creates a file the game lacks");

    fixture.clean_up_run();

    assert_eq!(fixture.game_file(SHARED), STOCK_BYTES, "cleanup restores what the run found");
    assert!(!fixture.game.join(ADDED).exists(), "cleanup removes what the run added");
    fixture.remove();
}

#[test]
fn a_run_puts_the_merge_into_the_archive_its_copies_go_into()
{
    let fixture = MergeFixture::new("merge-run-archived", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.put_files_into_an_archive();

    fixture.succeed(&["prepare-run", "default"]);

    assert_eq!(fixture.game_file(ARCHIVE), archive_with(JOINED_BYTES));
    assert_eq!(fixture.game_file(SHARED), STOCK_BYTES, "the loose file of that name is not touched");
    assert!(!fixture.game.join(ADDED).exists(), "nothing is placed loose");

    fixture.clean_up_run();

    assert_eq!(fixture.game_file(ARCHIVE), archive_with(b"the game's bytes"));
    fixture.remove();
}

#[test]
fn a_patch_edits_the_file_that_goes_into_an_archive()
{
    let fixture = MergeFixture::new("merge-patch-archived", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.put_files_into_an_archive();
    fixture.write_profile(serde_json::json!({
        "patches": { ADDED: [{ "op": "set-key", "key": "speed", "value": "9" }] }
    }));

    fixture.succeed(&["prepare-run", "default"]);

    let patched = fixture.game_file(ARCHIVE);
    assert_eq!(patched, archive_with(b"speed=9\ncolor=2\n"), "{}", String::from_utf8_lossy(&patched));
    fixture.clean_up_run();
    assert_eq!(fixture.game_file(ARCHIVE), archive_with(b"the game's bytes"));
    fixture.remove();
}

#[test]
fn a_patch_edits_the_merged_file()
{
    let fixture = MergeFixture::new("merge-patch", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.write_profile(serde_json::json!({
        "patches": { SHARED: [{ "op": "set-key", "key": "speed", "value": "9" }] }
    }));

    fixture.succeed(&["prepare-run", "default"]);

    let patched = String::from_utf8(fixture.game_file(SHARED)).expect("the patched file is text");
    assert!(patched.contains("speed=9"), "the patch edits the copy the merge kept from `first`: {patched}");
    assert!(patched.contains("color=2"), "and keeps the rest of the merge: {patched}");

    fixture.clean_up_run();

    assert_eq!(fixture.game_file(SHARED), STOCK_BYTES);
    fixture.remove();
}

#[test]
fn a_declined_merge_leaves_the_copy_that_wins()
{
    let fixture = MergeFixture::new(
        "merge-declined",
        &[("merge-game.decliner", MergeAnswer::Fixed(r#"{"merged":false}"#))],
    );

    fixture.succeed(&["prepare-run", "default"]);

    assert_eq!(fixture.game_file(SHARED), SECOND_BYTES);
    fixture.remove();
}

#[test]
fn a_stored_winner_is_deployed_unmerged()
{
    let fixture = MergeFixture::new("merge-winner", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.write_profile(serde_json::json!({ "winners": { SHARED: "first" } }));

    fixture.succeed(&["prepare-run", "default"]);

    assert_eq!(fixture.game_file(SHARED), FIRST_BYTES, "the user asked for this copy");
    assert_eq!(fixture.game_file(ADDED), JOINED_BYTES, "a target without a rule is still merged");
    fixture.remove();
}

#[test]
fn a_conflict_strategy_can_rule_a_merge_out()
{
    let fixture = MergeFixture::new("merge-strategy", &[("merge-game.joiner", MergeAnswer::Joined)]);
    // For the shared file it only names the winner, which leaves `second`'s
    // copy out of the run but not out of the merge.
    fixture.select_conflict_strategy(
        r#"{"decisions":[{"target":"data/shared.cfg","winner":"first"},{"target":"data/added.cfg","winner":"first","mergeable":false}]}"#,
    );

    fixture.succeed(&["prepare-run", "default"]);

    assert_eq!(fixture.game_file(SHARED), JOINED_BYTES, "every copy is merged, whichever wins");
    assert_eq!(fixture.game_file(ADDED), FIRST_BYTES, "the strategy says its copies cannot be merged");
    fixture.remove();
}

#[test]
fn a_merge_never_drops_a_winning_copy_it_could_not_read()
{
    // `third` is unpacked only while the run copies it, so no merge holds its
    // copy, and its copy is the one that wins.
    let fixture = MergeFixture::new("merge-unlisted", &[("merge-game.joiner", MergeAnswer::Joined)]);
    let archive = fixture.root.join("third.zip");
    write_zip(&archive, &[(SHARED, b"third\n")]);
    let config = fixture.game.join(".sa-mod-manager").join("mods").join("third");
    fs::create_dir_all(&config).expect("create mod config folder");
    let document = serde_json::json!({
        "version": 1,
        "id": "third",
        "package": archive.display().to_string(),
        "enabled": true,
        "install_roots": [{ "source": ".", "target": ".", "kind": "direct", "enabled": true, "optional": false }]
    });
    fs::write(config.join("mod.json"), document.to_string()).expect("write mod config");
    fixture.write_profile(serde_json::json!({
        "mods": profile_entries(&fixture.game, &["first", "second", "third"])
    }));

    let report = fixture.json(&["conflicts", "default", "--diff", "--json"]);
    assert!(report.to_string().contains("a later copy from third would be kept"), "the report warns: {report}");
    fixture.succeed(&["prepare-run", "default"]);

    assert_eq!(fixture.game_file(SHARED), b"third\n", "the copy that wins stays");
    assert_eq!(fixture.game_file(ADDED), JOINED_BYTES);

    fixture.clean_up_run();

    assert_eq!(fixture.game_file(SHARED), STOCK_BYTES);
    fixture.remove();
}

#[test]
fn the_players_own_data_is_never_merged()
{
    const PLAYER_FILE: &str = "data/player/progress.cfg";
    let fixture = MergeFixture::new("merge-player-data", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.declare_player_folder("Data/Player");
    fixture.write_mod("first", &[(PLAYER_FILE, FIRST_BYTES)]);
    fixture.write_mod("second", &[(PLAYER_FILE, SECOND_BYTES)]);

    fixture.succeed(&["prepare-run", "default"]);

    assert_eq!(fixture.game_file(PLAYER_FILE), SECOND_BYTES, "the winning copy stays as it is");
    assert_eq!(fixture.game_file(SHARED), JOINED_BYTES);
    fixture.remove();
}

#[test]
fn a_program_image_is_never_merged()
{
    let fixture = MergeFixture::new("merge-program", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.write_mod("first", &[("data/tool.bin", b"MZ first")]);
    fixture.write_mod("second", &[("data/tool.bin", b"MZ second")]);

    fixture.succeed(&["prepare-run", "default"]);

    assert_eq!(fixture.game_file("data/tool.bin"), b"MZ second");
    fixture.remove();
}
