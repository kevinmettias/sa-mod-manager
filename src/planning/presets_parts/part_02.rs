
/// Settings that differ between two documents, in identity order. Equal
/// settings are omitted, so the list is exactly what a mix can choose from.
pub(crate) fn diff_presets(base_text: &str, overlay: &[PresetEntry]) -> Vec<PresetDifference>
{
    let base_entries = parse_preset(base_text);
    let base_by_id: BTreeMap<String, PresetEntry> = base_entries
        .into_iter()
        .map(|entry| (entry_match_key(&entry), entry))
        .collect();
    let overlay_by_id: BTreeMap<String, PresetEntry> = overlay
        .iter()
        .map(|entry| (entry_match_key(entry), entry.clone()))
        .collect();
    let mut identities: BTreeSet<String> = base_by_id.keys().cloned().collect();
    identities.extend(overlay_by_id.keys().cloned());
    let mut differences = Vec::new();
    for identity in identities
    {
        let base = base_by_id.get(&identity);
        let overlay = overlay_by_id.get(&identity);
        if let (Some(base), Some(overlay)) = (base, overlay)
            && comparable_setting_value(&base.value) == comparable_setting_value(&overlay.value)
        {
            continue;
        }
        let template = base.or(overlay);
        let Some(template) = template else {
            continue;
        };
        differences.push(PresetDifference {
            identity: entry_id(template),
            key: template.key.clone(),
            section: template.section.clone(),
            base: base.map(|entry| PresetValueAt {
                value: entry.value.clone(),
                line: entry.line,
            }),
            overlay: overlay.map(|entry| PresetValueAt {
                value: entry.value.clone(),
                line: entry.line,
            }),
        });
    }
    return differences;
}

/// A mix expressed as a portable profile patch document, so a profile can
/// import it with `profile-import-patches` instead of materializing a new
/// config file. Validated through the same parser the runner uses.
pub(crate) fn preset_patch_document(
    base_text: &str,
    overlay: &[PresetEntry],
    selectors: &[String],
    target: &str,
) -> Result<serde_json::Value, AppError>
{
    let patches = selected_mix_patches(base_text, overlay, selectors).patches;
    let operations: Vec<serde_json::Value> = patches
        .iter()
        .map(|patch| {
            let mut object = serde_json::Map::new();
            object.insert(
                "op".to_string(),
                serde_json::Value::String("set-key".to_string()),
            );
            if let Some(key) = &patch.key
            {
                object.insert("key".to_string(), serde_json::Value::String(key.clone()));
            }
            if let Some(value) = &patch.value
            {
                object.insert(
                    "value".to_string(),
                    serde_json::Value::String(value.clone()),
                );
            }
            if let Some(section) = &patch.section
            {
                object.insert(
                    "section".to_string(),
                    serde_json::Value::String(section.clone()),
                );
            }
            return serde_json::Value::Object(object);
        })
        .collect();
    let mut targets = serde_json::Map::new();
    targets.insert(target.to_string(), serde_json::Value::Array(operations));
    let mut document = serde_json::Map::new();
    document.insert("patches".to_string(), serde_json::Value::Object(targets));
    let document = serde_json::Value::Object(document);
    let extra: BTreeMap<String, serde_json::Value> = document
        .as_object()
        .map(|object| {
            object
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default();
    parse_profile_patches(&extra)?;
    return Ok(document);
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn sections_keys_and_comments_parse()
    {
        let text = "; comment\n[GLOBAL]\nUseEffect=1\nKeyWithEquals=a=b\nbad line\n[SHADERS]\nTechnique=Levels\n";
        let entries = parse_preset(text);
        assert_eq!(entries.len(), SAMPLE_ENTRY_COUNT);
        assert_eq!(entries[0].section.as_deref(), Some("GLOBAL"));
        assert_eq!(entries[0].key, "UseEffect");
        assert_eq!(entries[1].value, "a=b");
        assert_eq!(entries[SECOND_ENTRY_INDEX].section.as_deref(), Some("SHADERS"));
    }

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
    fn mixing_random_updates_preserves_untouched_lines_and_is_idempotent()
    {
        for seed in 1..=SAMPLE_SEEDS
        {
            let mut state = seed;
            let key_count =
                MIN_GENERATED_KEYS + (next_seed(&mut state) % GENERATED_KEY_SPREAD) as usize;
            let mut base = String::from("; header\n");
            for section in ["A", "B"]
            {
                base.push_str(&format!("[{section}]\n"));
                for index in 0..key_count
                {
                    base.push_str(&format!(
                        "{section}Key{index}={}\n",
                        next_seed(&mut state) % PERCENT
                    ));
                }
            }
            let parsed = parse_preset(&base);
            let mut overlay = Vec::new();
            for entry in &parsed
            {
                if next_seed(&mut state).is_multiple_of(EVERY_THIRD_KEY)
                {
                    overlay.push(PresetEntry {
                        section: entry.section.clone(),
                        key: entry.key.clone(),
                        value: format!("new{}", next_seed(&mut state) % PERCENT),
                        line: 0,
                    });
                }
            }
            let mixed = mix_presets(&base, &overlay, &[]);
            let base_lines: Vec<&str> = base.lines().collect();
            let mixed_lines: Vec<&str> = mixed.text.lines().collect();
            assert_eq!(
                mixed_lines.len(),
                base_lines.len(),
                "seed {seed}: no line added or removed"
            );
            for (before, after) in base_lines.iter().zip(&mixed_lines)
            {
                let updated = before
                    .split_once('=')
                    .is_some_and(|(key, _)| overlay.iter().any(|entry| entry.key == key));
                if !updated
                {
                    assert_eq!(before, after, "seed {seed}: untouched line changed");
                }
            }
            for entry in &overlay
            {
                let expected = format!("{}={}", entry.key, entry.value);
                assert!(
                    mixed_lines.contains(&expected.as_str()),
                    "seed {seed}: {expected} missing"
                );
            }
            let again = mix_presets(&mixed.text, &overlay, &[]);
            assert_eq!(again.text, mixed.text, "seed {seed}: mixing is idempotent");
            assert_eq!(again.applied, 0, "seed {seed}: second mix changes nothing");
        }
    }

    fn next_seed(seed: &mut u64) -> u64
    {
        *seed = seed
            .wrapping_mul(LCG_MULTIPLIER)
            .wrapping_add(LCG_INCREMENT);
        return *seed >> LCG_SHIFT;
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
}
