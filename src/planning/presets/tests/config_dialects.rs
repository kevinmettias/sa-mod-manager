//! Tests of the setting syntax real config files use: spaced ENB names, tab-separated values and commented section headers.

use crate::planning::patches::apply_line_patches;
use super::*;

#[test]
fn spaced_enb_parameter_names_are_settings()
{
    // ENB shader files spell settings as `Bloom - Size=0.25` and
    // `CC: Gamma=0.85`; a whitespace-free key rule hid thousands of them.
    let base = "[ENBBLOOM.FX]\nBloom - Size=1.0\nCC: Gamma=0.85\nMF mode=false\n";
    let entries = parse_preset(base);
    let keys: Vec<&str> = entries.iter().map(|entry| entry.key.as_str()).collect();
    assert_eq!(keys, vec!["Bloom - Size", "CC: Gamma", "MF mode"]);

    let overlay = parse_preset(
        "[ENBBLOOM.FX]\nBloom - Size=0.25\nCC: Gamma=1.1\nMF mode=true\n",
    );
    let mix =
        selected_mix_patches(base, &overlay, &["ENBBLOOM.FX/Bloom - Size".to_string()]);
    let patches = mix.patches;
    let unmatched = mix.unmatched_selectors;
    assert_eq!(patches.len(), 1);
    let patch = patches.first().expect("one selected patch");
    assert_eq!(patch.key.as_deref(), Some("Bloom - Size"));
    assert_eq!(patch.value.as_deref(), Some("0.25")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
    assert!(unmatched.is_empty());
    let outcome = apply_line_patches(base, &patches);
    assert!(outcome.text.contains("Bloom - Size=0.25"), "{}", outcome.text);
    assert!(
        outcome.text.contains("CC: Gamma=0.85"),
        "unselected parameters stay: {}",
        outcome.text
    );
}

#[test]
fn tab_separated_settings_parse_and_mix()
{
    // GTA IV visualSettings.dat aligns `key<TAB>value`.
    let base = "heightReflect.width\t100.00\t\nheightReflect.height\t250.00\n";
    let entries = parse_preset(base);
    assert_eq!(entries.len(), SAMPLE_DIFF_COUNT);
    let first = entries.first().expect("a first setting");
    assert_eq!(first.key, "heightReflect.width");
    assert_eq!(first.value, "100.00"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

    let overlay = parse_preset("heightReflect.width\t120.00\nheightReflect.height\t250.00\n");
    let mix = selected_mix_patches(base, &overlay, &[]);
    let patches = mix.patches;
    let unmatched = mix.unmatched_selectors;
    assert_eq!(patches.len(), 1);
    assert!(unmatched.is_empty());
    let outcome = apply_line_patches(base, &patches);
    assert!(
        outcome.text.contains("heightReflect.width\t120.00"),
        "{:?}",
        outcome.text
    );
    assert!(
        outcome.text.contains("heightReflect.height\t250.00"),
        "the equal setting stays: {:?}",
        outcome.text
    );
}

#[test]
fn a_commented_section_header_still_scopes_its_settings()
{
    // Real ENB configs spell headers as `[LIGHT1] // sirens`. Treating the
    // whole line as the name left every later setting in the previous
    // section, where a mix could overwrite values from other sections.
    let base = "[ENGINE]\nQuality=1\n[LIGHT1] // sirens\nLightIntensity=1\n[LIGHT2] // street lights\nLightIntensity=2\n";
    let overlay = parse_preset(
        "[ENGINE]\nQuality=1\n[LIGHT1] // sirens\nLightIntensity=1\n[LIGHT2] // street lights\nLightIntensity=5\n",
    );
    let entries = parse_preset(base);
    let sections: Vec<Option<&str>> = entries
        .iter()
        .map(|entry| entry.section.as_deref())
        .collect();
    assert_eq!(
        sections,
        vec![Some("ENGINE"), Some("LIGHT1"), Some("LIGHT2")]
    );

    let differences = diff_presets(base, &overlay);
    assert_eq!(differences.len(), 1, "{differences:?}");
    assert_eq!(
        differences.first().expect("one difference").identity,
        "LIGHT2/LightIntensity"
    );
    let mix = selected_mix_patches(base, &overlay, &["*".to_string()]);
    let patches = mix.patches;
    let unmatched = mix.unmatched_selectors;
    assert_eq!(patches.len(), 1);
    assert!(unmatched.is_empty());
    let outcome = apply_line_patches(base, &patches);
    assert_eq!(
        outcome.text,
        "[ENGINE]\nQuality=1\n[LIGHT1] // sirens\nLightIntensity=1\n[LIGHT2] // street lights\nLightIntensity=5\n",
        "only LIGHT2's value changes"
    );
    assert_eq!(outcome.applied, 1);
}
