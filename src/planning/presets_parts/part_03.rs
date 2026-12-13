
#[cfg(test)]
mod diff_tests
{
    use crate::prelude::FixtureValue;
    use super::*;
    use crate::prelude::fs;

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
        assert_eq!(
            differences[0]
                .base
                .as_ref()
                .map(|value| value.value.as_str()),
            Some("1")
        );
        assert_eq!(
            differences[0]
                .overlay
                .as_ref()
                .map(|value| value.value.as_str()),
            Some("2")
        );
        assert!(differences[1].base.is_none(), "only in the overlay");
        assert!(differences[SECOND_ENTRY_INDEX].overlay.is_none(), "only in the base");
    }

    #[test]
    fn inline_comments_are_not_setting_differences()
    {
        let base = "[A]\nKey=0 // base note\nOther=1 // keep\n";
        let overlay = parse_preset("[A]\nKey=0 // overlay note\nOther=2 // new\n");
        let differences = diff_presets(base, &overlay);
        assert_eq!(differences.len(), 1, "{differences:?}");
        assert_eq!(differences[0].key, "Other");
        assert_eq!(
            differences[0]
                .overlay
                .as_ref()
                .map(|value| value.value.as_str()),
            Some("2 // new"),
            "the reported value keeps the line the file has"
        );

        let mix = selected_mix_patches(base, &overlay, &[]);
        let patches = mix.patches;
        let unmatched = mix.unmatched_selectors;
        assert_eq!(patches.len(), 1, "an equal value with another comment is not mixed");
        assert_eq!(patches[0].key.as_deref(), Some("Other"));
        assert_eq!(patches[0].value.as_deref(), Some("2 // new"));
        assert!(unmatched.is_empty());

        // Tab-separated inline comments are the same convention.
        let tabbed = parse_preset("[A]\nKey=0\t// overlay note\n");
        assert!(diff_presets("[A]\nKey=0\t// base note\n", &tabbed).is_empty());
    }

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
        assert_eq!(patches[0].key.as_deref(), Some("Bloom - Size"));
        assert_eq!(patches[0].value.as_deref(), Some("0.25")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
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
        assert_eq!(entries[0].key, "heightReflect.width");
        assert_eq!(entries[0].value, "100.00"); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats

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
        assert_eq!(patches[0].value.as_deref(), Some("0.9")); // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
        let outcome = apply_line_patches(base_repeated, &patches);
        assert_eq!( // test-values: allow: the compared values are strings (versions, settings text) containing digits, not floats
            outcome.text, "[A]\nClouds - Coverage=0.9\nClouds - Coverage=0.9\n",
            "every base occurrence follows the effective overlay value"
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
        assert_eq!(differences[0].identity, "LIGHT2/LightIntensity");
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

    #[test]
    fn a_mix_exports_as_a_profile_patch_document()
    {
        let base = "[EFFECT]\nSharp=1\n";
        let overlay = parse_preset("[EFFECT]\nSharp=5\n");
        let document =
            preset_patch_document(base, &overlay, &[], "Presets/custom.ini").fixture("document");
        let operations = document["patches"]["Presets/custom.ini"]
            .as_array()
            .fixture("operations");
        assert_eq!(operations.len(), 1);
        assert_eq!(operations[0]["op"], "set-key");
        assert_eq!(operations[0]["key"], "Sharp");
        assert_eq!(operations[0]["value"], "5");
        assert_eq!(operations[0]["section"], "EFFECT");
    }

    #[test]
    fn a_mix_plan_applies_each_pick_in_order()
    {
        use crate::prelude::fs;
        let dir = mix_plan_fixture("order");
        let first = dir.join("first.ini");
        let second = dir.join("second.ini");
        fs::write(&first, "[EFFECT]\nSharp=5\nSky=7\n").fixture("write first overlay");
        fs::write(&second, "[EFFECT]\nSharp=9\n").fixture("write second overlay");
        let picks = vec![
            PresetMixPlanPick {
                from: first.display().to_string(),
                only: vec!["EFFECT/Sharp".to_string()],
            },
            PresetMixPlanPick {
                from: second.display().to_string(),
                only: Vec::new(),
            },
        ];
        let (text, reports) = mix_preset_plan("[EFFECT]\nSharp=1\nSky=0\n", &picks)
            .fixture("apply mix plan");
        assert_eq!(text, "[EFFECT]\nSharp=9\nSky=0\n");
        assert_eq!(reports.len(), SAMPLE_DIFF_COUNT);
        assert_eq!(reports[0].applied, 1);
        assert_eq!(reports[1].applied, 1);
        fs::remove_dir_all(&dir).fixture("remove fixture");
    }

    #[test]
    fn a_saved_mix_plan_matches_the_reader()
    {
        let picks = vec![
            PresetMixPlanPick {
                from: "overlay.ini".to_string(),
                only: vec!["EFFECT/Sharp".to_string()],
            },
            PresetMixPlanPick {
                from: "other.ini".to_string(),
                only: Vec::new(),
            },
        ];
        let document = preset_mix_plan_document(&picks);
        assert_eq!(document["version"], 1);
        assert_eq!(document["picks"][0]["from"], "overlay.ini");
        assert_eq!(document["picks"][0]["only"][0], "EFFECT/Sharp");
        assert!(
            document["picks"][1].get("only").is_none(),
            "empty only is omitted"
        );
    }

    #[test]
    fn a_legacy_code_page_preset_reads_and_reencodes_unchanged()
    {
        use crate::parsing::encode_text_strict;
        let dir = std::env::temp_dir().join(format!(
            "sa-mod-manager-preset-encoding-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).fixture("create fixture");
        let path = dir.join("enbseries.ini");
        let mut bytes = b"[GENERAL]\r\nName=Animac".to_vec();
        bytes.extend_from_slice(&SAMPLE_ENCODED_BYTES);
        bytes.extend_from_slice(b"o\r\nKey=1\r\n");
        fs::write(&path, &bytes).fixture("write fixture");
        let document = read_preset_document(&path).fixture("read legacy preset");
        assert_eq!(document.encoding, TextEncoding::Windows1252);
        assert!(document.text.contains("Animacção"), "{}", document.text);
        assert!(
            document.text.contains("\r\n"),
            "line endings survive decoding"
        );
        assert_eq!(
            encode_text_strict(&document.text, document.encoding).fixture("representable"),
            bytes,
            "re-encoding reproduces the original bytes"
        );
        fs::remove_dir_all(&dir).fixture("remove fixture");
    }

    #[test]
    fn a_newer_mix_plan_version_is_refused()
    {
        use crate::prelude::fs;
        let dir = mix_plan_fixture("version");
        let plan_path = dir.join("plan.json");
        fs::write(&plan_path, r#"{"version": 9, "picks": []}"#).fixture("write plan");
        let error = read_preset_mix_plan(&plan_path).expect_err("newer version is refused");
        assert!(
            format!("{error}").contains("newer than this manager supports"),
            "{error}"
        );
        fs::remove_dir_all(&dir).fixture("remove fixture");
    }

    fn mix_plan_fixture(name: &str) -> std::path::PathBuf
    {
        use crate::prelude::{env, fs, unix_now};
        let dir = env::temp_dir().join(format!(
            "sa-mix-plan-{name}-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&dir).fixture("create fixture dir");
        return dir;
    }
}
