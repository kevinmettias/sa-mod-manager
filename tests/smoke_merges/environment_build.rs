//! `environment build` writes the merge into the isolated root and records it.

use super::fixture::{
    ARCHIVE, JOINED_BYTES, MergeAnswer, MergeFixture, SECOND_BYTES, SHARED, STOCK_BYTES, archive_with,
};

fn is_stale(fixture: &MergeFixture) -> bool
{
    let status = fixture.json(&["environment", "status", "default", "--json"]);
    return status
        .pointer("/stale")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or_else(|| panic!("the status says whether it is stale: {status}"));
}

#[test]
fn an_environment_holds_the_merge_and_verifies()
{
    let fixture = MergeFixture::new("merge-environment", &[("merge-game.joiner", MergeAnswer::Joined)]);

    fixture.succeed(&["environment", "build", "default"]);

    assert_eq!(fixture.environment_file(SHARED), JOINED_BYTES);
    assert_eq!(fixture.game_file(SHARED), STOCK_BYTES, "the installed game is not touched");
    fixture.succeed(&["environment", "verify", "default"]);
    assert!(!is_stale(&fixture), "a fresh build is current");
    fixture.remove();
}

#[test]
fn an_environment_holds_the_merge_in_the_archive_its_copies_go_into()
{
    let fixture = MergeFixture::new("merge-environment-archived", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.put_files_into_an_archive();

    fixture.succeed(&["environment", "build", "default"]);

    assert_eq!(fixture.environment_file(ARCHIVE), archive_with(JOINED_BYTES));
    assert_eq!(fixture.environment_file(SHARED), STOCK_BYTES, "the loose file of that name is the game's");
    assert_eq!(fixture.game_file(ARCHIVE), archive_with(b"the game's bytes"), "the installed game is not touched");
    fixture.succeed(&["environment", "verify", "default"]);
    assert!(!is_stale(&fixture), "a fresh build is current");
    fixture.remove();
}

#[test]
fn an_updated_merge_plugin_makes_an_environment_stale()
{
    let fixture = MergeFixture::new("merge-stale", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.succeed(&["environment", "build", "default"]);

    fixture.write_plugin("merge-game.joiner", MergeAnswer::Fixed(r#"{"merged":false}"#));

    assert!(is_stale(&fixture), "the plugin would now write other bytes");
    fixture.remove();
}

#[test]
fn a_loader_file_two_mods_ship_is_not_merged()
{
    let fixture = MergeFixture::new("merge-loader", &[("merge-game.joiner", MergeAnswer::Joined)]);
    fixture.write_mod("first", &[("d3d9.dll", b"proxy one")]);
    fixture.write_mod("second", &[("d3d9.dll", b"proxy two")]);

    fixture.succeed(&["environment", "build", "default", "--force"]);

    assert_eq!(fixture.environment_file("d3d9.dll"), b"proxy two");
    assert_eq!(fixture.environment_file(SHARED), JOINED_BYTES);
    fixture.remove();
}

#[test]
fn a_refused_merge_refuses_the_build()
{
    let fixture = MergeFixture::new(
        "merge-build-refused",
        &[("merge-game.broken", MergeAnswer::Fixed(r#"{"merged":"yes"}"#))],
    );

    let refused = fixture.refuse(&["environment", "build", "default"]);

    assert!(refused.contains("merge-game.broken"), "the refusal names the plugin: {refused}");
    assert!(
        !super::fixture::environment_root(&fixture.game).exists(),
        "no half-built environment is left"
    );
    fixture.write_plugin("merge-game.broken", MergeAnswer::Fixed(r#"{"merged":false}"#));
    fixture.succeed(&["environment", "build", "default"]);
    assert_eq!(fixture.environment_file(SHARED), SECOND_BYTES);
    fixture.remove();
}
