//! Tests of what counts as a changed setting: differing values, inline comments and repeated keys.

use crate::planning::patches::apply_line_patches;
use super::*;

#[test]
fn diff_lists_only_differing_settings_with_both_sides()
{
    let base = "[A]\nSame=1\nChanged=1\n[OnlyBase]\nK=2\n";
    let overlay = parse_preset("[A]\nSame=1\nChanged=2\nOnlyOverlay=3\n");
    let differences = diff_presets(base, &overlay);
    let ids: Vec<&str> = differences
        .iter()
        .map(|difference| difference.identity.as_str())
        .collect();
    assert_eq!(ids, vec!["A/Changed", "A/OnlyOverlay", "OnlyBase/K"]);
    let changed = differences.first().expect("the changed setting");
    assert_eq!(
        changed.base.as_ref().map(|value| value.value.as_str()),
        Some("1")
    );
    assert_eq!(
        changed.overlay.as_ref().map(|value| value.value.as_str()),
        Some("2")
    );
    assert!(
        differences.get(1).expect("the overlay-only setting").base.is_none(),
        "only in the overlay"
    );
    assert!(
        differences.get(SECOND_ENTRY_INDEX).expect("the base-only setting").overlay.is_none(),
        "only in the base"
    );
}

#[test]
fn inline_comments_are_not_setting_differences()
{
    let base = "[A]\nKey=0 // base note\nOther=1 // keep\n";
    let overlay = parse_preset("[A]\nKey=0 // overlay note\nOther=2 // new\n");
    let differences = diff_presets(base, &overlay);
    assert_eq!(differences.len(), 1, "{differences:?}");
    let other = differences.first().expect("one difference");
    assert_eq!(other.key, "Other");
    assert_eq!(
        other.overlay.as_ref().map(|value| value.value.as_str()),
        Some("2 // new"),
        "the reported value keeps the line the file has"
    );

    let mix = selected_mix_patches(base, &overlay, &[]);
    let patches = mix.patches;
    let unmatched = mix.unmatched_selectors;
    assert_eq!(patches.len(), 1, "an equal value with another comment is not mixed");
    let patch = patches.first().expect("one patch");
    assert_eq!(patch.key.as_deref(), Some("Other"));
    assert_eq!(patch.value.as_deref(), Some("2 // new"));
    assert!(unmatched.is_empty());

    // Tab-separated inline comments are the same convention.
    let tabbed = parse_preset("[A]\nKey=0\t// overlay note\n");
    assert!(diff_presets("[A]\nKey=0\t// base note\n", &tabbed).is_empty());
}

#[test]
fn a_repeated_overlay_key_mixes_its_effective_value_once()
{
    // The real ethmods enblighting.fx.ini repeats `Clouds - Coverage`; the
    // last occurrence is the effective setting.
    let base = "[A]\nClouds - Coverage=0.4\n";
    let overlay = parse_preset("[A]\nClouds - Coverage=0.0\nClouds - Coverage=0.4\n");
    let patches = selected_mix_patches(base, &overlay, &[]).patches;
    assert!(patches.is_empty(), "the effective value matches: {patches:?}");

    let base_repeated = "[A]\nClouds - Coverage=0.0\nClouds - Coverage=0.4\n";
    let patches = selected_mix_patches(base_repeated, &overlay, &[]).patches;
    assert!(
        patches.is_empty(),
        "identical effective settings do not patch: {patches:?}"
    );

    let changed = parse_preset("[A]\nClouds - Coverage=0.0\nClouds - Coverage=0.9\n");
    let patches = selected_mix_patches(base, &changed, &[]).patches;
    assert_eq!(patches.len(), 1);
    assert_eq!(patches.first().expect("one patch").value.as_deref(), Some("0.9")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    let outcome = apply_line_patches(base_repeated, &patches);
    assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        outcome.text, "[A]\nClouds - Coverage=0.9\nClouds - Coverage=0.9\n",
        "every base occurrence follows the effective overlay value"
    );
}
