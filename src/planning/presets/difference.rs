//! The settings that differ between two preset documents.

use crate::prelude::comparable_setting_value;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use super::{PresetEntry, parse_preset, entry_match_key, entry_id};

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
