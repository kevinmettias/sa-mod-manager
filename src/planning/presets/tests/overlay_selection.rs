//! Tests of which overlay settings a mix selects: shared keys, `--only` selectors, section wildcards and case-insensitive matching.

use super::*;

#[test]
fn mixing_applies_shared_or_selected_overlay_values()
{
    let base = "; base\n[ENVIRONMENT]\nSky=0\nClouds=1\n[EFFECT]\nSharp=1\n";
    let overlay = parse_preset("[ENVIRONMENT]\nSky=2\nClouds=3\nNew=4\n[EFFECT]\nSharp=5\n");
    let all = mix_presets(base, &overlay, &[]);
    assert!(all.text.contains("Sky=2"), "{}", all.text);
    assert!(all.text.contains("Clouds=3"));
    assert!(all.text.contains("Sharp=5"));
    assert!(
        !all.text.contains("New=4"),
        "without --only, only shared settings apply: {}",
        all.text
    );
    assert!(all.text.starts_with("; base"), "layout is preserved");

    let only = mix_presets(base, &overlay, &["ENVIRONMENT/Clouds".to_string()]);
    assert!(only.text.contains("Clouds=3"));
    assert!(only.text.contains("Sky=0"), "unselected settings are untouched");
    assert!(only.text.contains("Sharp=1"));
    assert_eq!(only.applied, 1);
}

#[test]
fn a_section_wildcard_selects_every_setting_in_the_section()
{
    let base = "[EFFECT]\nA=1\nB=1\n[SHADOW]\nC=1\n";
    let overlay = parse_preset("[EFFECT]\nA=2\nB=2\nD=9\n[SHADOW]\nC=2\n");
    let mixed = mix_presets(base, &overlay, &["EFFECT/*".to_string()]);
    assert!(mixed.text.contains("A=2"));
    assert!(mixed.text.contains("B=2"));
    assert!(mixed.text.contains("C=1"), "other sections are untouched");
    assert!(mixed.text.contains("D=9"), "new keys in the section are added");
    assert_eq!(mixed.applied, SAMPLE_ENTRY_COUNT);
    assert!(mixed.unmatched_selectors.is_empty());

    let every = mix_presets(base, &overlay, &["*".to_string()]);
    assert!(every.text.contains("C=2"));
    assert!(every.unmatched_selectors.is_empty());
}

#[test]
fn config_sections_and_keys_match_case_insensitively()
{
    let base = "[MAIN]
AimingZoomFix=1
[MISC]
DefaultCameraAngleInTLAD=1
";
    let overlay = parse_preset(
        "[main]
aimingzoomfix=0
[Misc]
defaultcameraangleintlad=0
",
    );
    let differences = diff_presets(base, &overlay);
    assert_eq!(differences.len(), SAMPLE_DIFF_COUNT, "{differences:?}");
    assert!(differences
        .iter()
        .all(|difference| difference.base.is_some() && difference.overlay.is_some()));

    let mixed = mix_presets(
        base,
        &overlay,
        &["misc/defaultcameraangleintlad".to_string()],
    );
    assert!(
        mixed.text.contains("DefaultCameraAngleInTLAD=0"),
        "the base spelling is patched: {}",
        mixed.text
    );
    assert!(mixed.text.contains("AimingZoomFix=1"));
    assert_eq!(mixed.applied, 1);
    assert!(mixed.unmatched_selectors.is_empty());
}

#[test]
fn a_selector_that_matches_nothing_is_reported()
{
    let mixed = mix_presets("[A]\nK=1\n", &parse_preset("[A]\nK=2\n"), &[
        "A/Missing".to_string(),
    ]);
    assert_eq!(mixed.applied, 0);
    assert_eq!(mixed.unmatched_selectors, vec!["A/Missing".to_string()]);
}
