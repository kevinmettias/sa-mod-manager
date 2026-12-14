//! Mixing an overlay preset into a base: the selectors that pick settings and the set-key patches that apply them.

use crate::planning::patches::{
    LinePatch, PatchOperation, apply_line_patches,
};
use crate::prelude::comparable_setting_value;
use std::collections::{BTreeMap, BTreeSet};
use super::{PresetEntry, parse_preset, entry_match_key};

/// A mix of two configuration documents: the base text with the selected
/// overlay values applied, using the same key operations a profile patch uses.
pub(crate) struct PresetMix
{
    pub(crate) text: String,
    pub(crate) applied: usize,
    pub(crate) unmatched_keys: Vec<String>,
    pub(crate) unmatched_selectors: Vec<String>,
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

pub(crate) struct MixPatches
{
    pub(crate) patches: Vec<LinePatch>,
    pub(crate) unmatched_selectors: Vec<String>,
}

/// Whether a `--only` selector names this entry. A selector may be
/// `Section/Key`, a bare `Key` that matches in any section, `Section/*` for
/// every setting in one section (adding keys the base lacks), or `*` for
/// every setting in the overlay.
pub(super) fn is_selector_match(selector: &str, entry: &PresetEntry) -> bool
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
