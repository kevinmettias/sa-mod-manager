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
