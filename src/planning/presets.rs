use crate::planning::patches::{LinePatch, PatchOperation, apply_line_patches};
use crate::prelude::{AppError, MAX_CONTROL_FILE_BYTES, read_capped};
use serde::Serialize;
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
        if let Some(name) = section_header(line)
        {
            section = Some(name);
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

fn section_header(line: &str) -> Option<String>
{
    let inner = line.strip_prefix('[')?.strip_suffix(']')?;
    let name = inner.trim();
    if name.is_empty()
    {
        return None;
    }
    return Some(name.to_string());
}

fn is_comment_line(line: &str) -> bool
{
    return line.starts_with(';') || line.starts_with('#') || line.starts_with("//");
}

fn split_setting(line: &str) -> Option<(&str, &str)>
{
    let (key, value) = line.split_once('=')?;
    let key = key.trim();
    if key.is_empty() || key.contains(char::is_whitespace)
    {
        return None;
    }
    return Some((key, value.trim()));
}

/// Read and parse a configuration file.
pub(crate) fn inspect_preset(path: &Path) -> Result<Vec<PresetEntry>, AppError>
{
    let text = read_capped(path, MAX_CONTROL_FILE_BYTES)?;
    return Ok(parse_preset(&text));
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

/// Whether a `--only` selector names this entry. A selector may be
/// `Section/Key`, or a bare `Key` that matches in any section.
fn selector_matches(selector: &str, entry: &PresetEntry) -> bool
{
    if entry.key == selector
    {
        return true;
    }
    return entry.section.as_deref() == selector.rsplit_once('/').map(|(section, _)| section)
        && selector.ends_with(&format!("/{}", entry.key));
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
    let base_entries = parse_preset(base_text);
    let base_values: BTreeMap<String, String> = base_entries
        .into_iter()
        .map(|entry| (entry_id(&entry), entry.value))
        .collect();
    let mut patches = Vec::new();
    let mut used_selectors: BTreeSet<String> = BTreeSet::new();
    for entry in overlay
    {
        let id = entry_id(entry);
        let selected = if selectors.is_empty()
        {
            base_values.contains_key(&id)
        }
        else
        {
            selectors
                .iter()
                .any(|selector| selector_matches(selector, entry))
        };
        if !selected
        {
            continue;
        }
        for selector in selectors
        {
            if selector_matches(selector, entry)
            {
                used_selectors.insert(selector.clone());
            }
        }
        if base_values.get(&id) == Some(&entry.value)
        {
            continue;
        }
        patches.push(LinePatch {
            operation: PatchOperation::SetKey,
            match_text: None,
            line: None,
            key: Some(entry.key.clone()),
            value: Some(entry.value.clone()),
            section: entry.section.clone(),
        });
    }
    let unmatched_selectors: Vec<String> = selectors
        .iter()
        .filter(|selector| !used_selectors.contains(*selector))
        .cloned()
        .collect();
    let outcome = apply_line_patches(base_text, &patches);
    return PresetMix {
        text: outcome.text,
        applied: outcome.applied,
        unmatched_keys: outcome.unmatched,
        unmatched_selectors,
    };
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
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].section.as_deref(), Some("GLOBAL"));
        assert_eq!(entries[0].key, "UseEffect");
        assert_eq!(entries[1].value, "a=b");
        assert_eq!(entries[2].section.as_deref(), Some("SHADERS"));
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
    fn a_selector_that_matches_nothing_is_reported()
    {
        let mixed = mix_presets("[A]\nK=1\n", &parse_preset("[A]\nK=2\n"), &[
            "A/Missing".to_string(),
        ]);
        assert_eq!(mixed.applied, 0);
        assert_eq!(mixed.unmatched_selectors, vec!["A/Missing".to_string()]);
    }
}
