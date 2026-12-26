//! A merge plugin that fails or contradicts another refuses the run, and the game is put back.

use super::fixture::{ADDED, MergeAnswer, MergeFixture, SHARED, STOCK_BYTES};

fn assert_game_untouched(fixture: &MergeFixture)
{
    assert_eq!(fixture.game_file(SHARED), STOCK_BYTES, "the refused run is rolled back");
    assert!(!fixture.game.join(ADDED).exists(), "nothing the refused run added is left");
}

#[test]
fn a_malformed_answer_refuses_the_run_and_rolls_it_back()
{
    let fixture = MergeFixture::new(
        "merge-malformed",
        &[("merge-game.broken", MergeAnswer::Fixed(r#"{"merged":true,"content_hex":"zz"}"#))],
    );

    let refused = fixture.refuse(&["prepare-run", "default"]);

    assert!(refused.contains("merge-game.broken"), "the refusal names the plugin: {refused}");
    assert_game_untouched(&fixture);
    fixture.remove();
}

#[test]
fn two_plugins_with_different_merges_refuse_the_run_naming_both()
{
    let fixture = MergeFixture::new(
        "merge-ambiguous",
        &[
            ("merge-game.joiner", MergeAnswer::Joined),
            ("merge-game.other", MergeAnswer::Fixed(r#"{"merged":true,"content_hex":"6f74686572"}"#)),
        ],
    );

    let refused = fixture.refuse(&["prepare-run", "default"]);

    assert!(refused.contains("ambiguous"), "the refusal says why: {refused}");
    assert!(refused.contains("merge-game.joiner"), "the refusal names both plugins: {refused}");
    assert!(refused.contains("merge-game.other"), "the refusal names both plugins: {refused}");
    assert_game_untouched(&fixture);
    fixture.remove();
}
