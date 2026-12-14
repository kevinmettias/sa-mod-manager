use crate::planning::patches::{
    LinePatch, PatchOperation, apply_line_patches, parse_profile_patches,
};

/// Fixture values shared by the test modules: the preset under judgment is
/// what these name.
#[cfg(test)]
const SAMPLE_ENTRY_COUNT: usize = 3;
#[cfg(test)]
const SECOND_ENTRY_INDEX: usize = 2;
#[cfg(test)]
const SAMPLE_DIFF_COUNT: usize = 2;
#[cfg(test)]
const LCG_MULTIPLIER: u64 = 6364136223846793005;
#[cfg(test)]
const LCG_INCREMENT: u64 = 1442695040888963407;
#[cfg(test)]
const LCG_SHIFT: u32 = 33;
#[cfg(test)]
const SAMPLE_SEEDS: u64 = 40;
#[cfg(test)]
const MIN_GENERATED_KEYS: usize = 3;
#[cfg(test)]
const GENERATED_KEY_SPREAD: u64 = 6;
#[cfg(test)]
const PERCENT: u64 = 100;
#[cfg(test)]
const EVERY_THIRD_KEY: u64 = 3;
#[cfg(test)]
const SAMPLE_ENCODED_BYTES: [u8; 2] = [0xE7, 0xE3];
use crate::prelude::{
    AppError, MAX_CONTROL_FILE_BYTES, TextEncoding, read_capped,
    read_text_any_encoding_capped, comparable_setting_value, section_header_name,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// One setting line in a key/value configuration file (`ReShade.ini`, a
/// ReShade preset, `enbseries.ini`, `enblocal.ini`, or any similar config).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetEntry
{
    /// The `[Section]` the line sits in, when the file uses sections.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) section: Option<String>,
    pub(crate) key: String,
    pub(crate) value: String,
    /// 1-based line number in the source file.
    pub(crate) line: usize,
}

/// Parse a key/value configuration document. Comments (`;`, `#`, `//`) and
/// lines without `=` are ignored; `[Section]` headers scope the lines after
/// them. The first `=` separates key and value, so values may contain `=`.
pub(crate) fn parse_preset(text: &str) -> Vec<PresetEntry>
{
    let mut entries = Vec::new();
    let mut section: Option<String> = None;
    for (index, raw) in text.lines().enumerate()
    {
        let line = raw.trim();
        if line.is_empty()
        {
            continue;
        }
        if let Some(name) = section_header_name(line)
        {
            section = Some(name.to_string());
            continue;
        }
        if is_comment_line(line)
        {
            continue;
        }
        let Some((key, value)) = split_setting(line) else {
            continue;
        };
        entries.push(PresetEntry {
            section: section.clone(),
            key: key.to_string(),
            value: value.to_string(),
            line: index + 1,
        });
    }
    return entries;
}

fn is_comment_line(line: &str) -> bool
{
    return line.starts_with(';') || line.starts_with('#') || line.starts_with("//");
}

fn split_setting(line: &str) -> Option<(&str, &str)>
{
    if let Some((key, value)) = line.split_once('=')
    {
        let key = key.trim();
        if key.is_empty()
        {
            return None;
        }
        // Keys may contain spaces: ENB shader parameter files spell settings as
        // `Bloom - Size=0.25` or `CC: Gamma=0.85`, and those are real settings.
        return Some((key, value.trim()));
    }
    // Tab-separated key/value files (`visualSettings.dat`) align the value with
    // a tab. The key must be one token; prose lines are not settings.
    let (key, value) = line.split_once('\t')?;
    let key = key.trim();
    if key.is_empty() || key.contains(char::is_whitespace)
    {
        return None;
    }
    return Some((key, value.trim()));
}

/// A configuration document plus the encoding it was stored in, so a mix can
/// be written back in the same code page instead of silently becoming UTF-8.
pub(crate) struct PresetDocument
{
    pub(crate) text: String,
    pub(crate) encoding: TextEncoding,
}

/// Read a preset/config document as text, decoding legacy Windows code pages
/// (ENB/ReShade presets are commonly cp1252) and stripping a UTF-8 BOM.
pub(crate) fn read_preset_document(path: &Path) -> Result<PresetDocument, AppError>
{
    let (text, encoding) = read_text_any_encoding_capped(path, MAX_CONTROL_FILE_BYTES)?;
    return Ok(PresetDocument { text, encoding });
}

pub(crate) fn inspect_preset(path: &Path) -> Result<Vec<PresetEntry>, AppError>
{
    let document = read_preset_document(path)?;
    return Ok(parse_preset(&document.text));
}

/// A mix of two configuration documents: the base text with the selected
/// overlay values applied, using the same key operations a profile patch uses.
pub(crate) struct PresetMix
{
    pub(crate) text: String,
    pub(crate) applied: usize,
    pub(crate) unmatched_keys: Vec<String>,
    pub(crate) unmatched_selectors: Vec<String>,
}

/// Identity of a setting: section plus key.
fn entry_id(entry: &PresetEntry) -> String
{
    return match &entry.section
    {
        Some(section) => format!("{section}/{}", entry.key),
        None => entry.key.clone(),
    };
}

/// Read a reusable mix recipe: ordered overlays, each applied only for the
/// selectors it names (every shared setting when it names none). Versioned like
/// the compose plan, so a newer document is refused rather than misread.
pub(crate) fn read_preset_mix_plan(path: &Path) -> Result<Vec<PresetMixPlanPick>, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    let plan: PresetMixPlanFile = serde_json::from_str(&text).map_err(|err| {
        AppError::Usage(format!("invalid preset mix plan {}: {err}", path.display()))
    })?;
    if plan.version > PRESET_MIX_PLAN_VERSION
    {
        return Err(AppError::Usage(format!(
            "preset mix plan {} is version {}, newer than this manager supports (max {PRESET_MIX_PLAN_VERSION})",
            path.display(),
            plan.version
        )));
    }
    return Ok(plan.picks);
}

/// A reusable mix recipe for a set of picks: versioned exactly like the
/// reader accepts, so `preset mix ... --save-plan` writes a document
/// `preset mix-plan --plan` replays without edits.
pub(crate) fn preset_mix_plan_document(picks: &[PresetMixPlanPick]) -> serde_json::Value
{
    let entries: Vec<serde_json::Value> = picks
        .iter()
        .map(|pick| {
            let mut object = serde_json::Map::new();
            object.insert("from".to_string(), serde_json::Value::String(pick.from.clone()));
            if !pick.only.is_empty()
            {
                object.insert("only".to_string(), serde_json::json!(pick.only));
            }
            return serde_json::Value::Object(object);
        })
        .collect();
    return serde_json::json!({
        "version": PRESET_MIX_PLAN_VERSION,
        "picks": entries,
    });
}

const PRESET_MIX_PLAN_VERSION: u32 = 1;

/// One overlay of a `preset mix-plan` document: a source preset and the
/// settings it contributes. With no `only`, every setting the current result
/// already has takes the source's value when the values differ.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct PresetMixPlanPick
{
    pub(crate) from: String,
    #[serde(default)]
    pub(crate) only: Vec<String>,
}

#[derive(Deserialize)]
struct PresetMixPlanFile
{
    version: u32,
    picks: Vec<PresetMixPlanPick>,
}

/// Apply an ordered mix recipe: each pick is one preset file whose selected
/// settings replace the current result's values, so later picks see earlier
/// results — the same outcome as running `preset mix` once per overlay, but a
/// single document names where every value came from.
pub(crate) fn mix_preset_plan(
    base_text: &str,
    picks: &[PresetMixPlanPick],
) -> Result<(String, Vec<PresetMixPlanPickReport>), AppError>
{
    let mut text = base_text.to_string();
    let mut reports = Vec::new();
    for pick in picks
    {
        let overlay = inspect_preset(Path::new(&pick.from))?;
        let mixed = mix_presets(&text, &overlay, &pick.only);
        text = mixed.text;
        reports.push(PresetMixPlanPickReport {
            source: pick.from.clone(),
            applied: mixed.applied,
            unmatched_keys: mixed.unmatched_keys,
            unmatched_selectors: mixed.unmatched_selectors,
        });
    }
    return Ok((text, reports));
}

/// Mix an overlay document into a base: the base keeps its layout, comments and
/// untouched lines; selected overlay values replace matching keys (or add a
/// missing key, exactly like a profile `set-key` patch). With no selectors,
/// every key the base already has takes the overlay's value when the values
/// differ — an overlay pass, not a full-file replace.
pub(crate) fn mix_presets(
    base_text: &str,
    overlay: &[PresetEntry],
    selectors: &[String],
) -> PresetMix
{
    let mix = selected_mix_patches(base_text, overlay, selectors);
    let patches = mix.patches;
    let unmatched_selectors = mix.unmatched_selectors;
    let outcome = apply_line_patches(base_text, &patches);
    return PresetMix {
        text: outcome.text,
        applied: outcome.applied,
        unmatched_keys: outcome.unmatched,
        unmatched_selectors,
    };
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetMixPlanPickReport
{
    pub(crate) source: String,
    pub(crate) applied: usize,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) unmatched_keys: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) unmatched_selectors: Vec<String>,
}

/// The `set-key` operations a mix would apply, plus any selector that named
/// nothing in the overlay.
pub(crate) fn selected_mix_patches(
    base_text: &str,
    overlay: &[PresetEntry],
    selectors: &[String],
) -> MixPatches
{
    let base_by_id: BTreeMap<String, PresetEntry> = parse_preset(base_text)
        .into_iter()
        .map(|entry| (entry_match_key(&entry), entry))
        .collect();
    // A file may repeat a key; the last occurrence is the effective setting.
    // Comparing an earlier, shadowed occurrence against the base's effective
    // value would emit a patch that changes a key whose effective value already
    // matches (a real ENB shader file repeats `Clouds - Coverage`).
    let overlay_by_id: BTreeMap<String, PresetEntry> = overlay
        .iter()
        .map(|entry| (entry_match_key(entry), entry.clone()))
        .collect();
    let mut patches = Vec::new();
    let mut used_selectors: BTreeSet<String> = BTreeSet::new();
    for entry in overlay_by_id.values()
    {
        let id = entry_match_key(entry);
        let matched_base = base_by_id.get(&id);
        let selected = if selectors.is_empty()
        {
            matched_base.is_some()
        }
        else
        {
            selectors
                .iter()
                .any(|selector| is_selector_match(selector, entry))
        };
        if !selected
        {
            continue;
        }
        for selector in selectors
        {
            if is_selector_match(selector, entry)
            {
                used_selectors.insert(selector.clone());
            }
        }
        if matched_base.is_some_and(|base| {
            comparable_setting_value(&base.value) == comparable_setting_value(&entry.value)
        })
        {
            continue;
        }
        // Prefer the base file's spelling so the patch edits the existing
        // line; an overlay-only key keeps its own section/key.
        let (section, key) = matched_base
            .map(|base| (base.section.clone(), base.key.clone()))
            .unwrap_or_else(|| (entry.section.clone(), entry.key.clone()));
        patches.push(LinePatch {
            operation: PatchOperation::SetKey,
            match_text: None,
            line: None,
            key: Some(key),
            value: Some(entry.value.clone()),
            section,
        });
    }
    let unmatched_selectors: Vec<String> = selectors
        .iter()
        .filter(|selector| !used_selectors.contains(*selector))
        .cloned()
        .collect();
    return MixPatches { patches, unmatched_selectors };
}

/// Case-insensitive identity used to compare a setting across config files:
/// INI sections and keys are conventionally case-insensitive, so
/// `DefaultCameraAngleInTLAD` and `DefaultCameraAngleInTLaD` are one setting.
fn entry_match_key(entry: &PresetEntry) -> String
{
    return match &entry.section
    {
        Some(section) => format!(
            "{}/{}",
            section.to_ascii_lowercase(),
            entry.key.to_ascii_lowercase()
        ),
        None => entry.key.to_ascii_lowercase(),
    };
}

pub(crate) struct MixPatches
{
    pub(crate) patches: Vec<LinePatch>,
    pub(crate) unmatched_selectors: Vec<String>,
}

/// Whether a `--only` selector names this entry. A selector may be
/// `Section/Key`, a bare `Key` that matches in any section, `Section/*` for
/// every setting in one section (adding keys the base lacks), or `*` for
/// every setting in the overlay.
fn is_selector_match(selector: &str, entry: &PresetEntry) -> bool
{
    if selector == "*"
    {
        return true;
    }
    if let Some(section) = selector.strip_suffix("/*")
    {
        return entry
            .section
            .as_deref()
            .is_some_and(|candidate| candidate.eq_ignore_ascii_case(section));
    }
    if entry.key.eq_ignore_ascii_case(selector)
    {
        return true;
    }
    let Some((section, key)) = selector.rsplit_once('/') else
    {
        return false;
    };
    return entry
        .section
        .as_deref()
        .is_some_and(|candidate| candidate.eq_ignore_ascii_case(section))
        && entry.key.eq_ignore_ascii_case(key);
}

/// One setting's value and where it was written.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetValueAt
{
    pub(crate) value: String,
    pub(crate) line: usize,
}

/// A setting that differs between two documents (or exists in only one).
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetDifference
{
    /// `Section/Key`, or `Key` when the document has no sections.
    pub(crate) identity: String,
    pub(crate) key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) base: Option<PresetValueAt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) overlay: Option<PresetValueAt>,
}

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
