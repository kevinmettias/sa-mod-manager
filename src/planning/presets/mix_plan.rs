//! Reusable mix recipes: the versioned plan document, its reader, and the replay of its ordered picks.

use crate::prelude::{
    AppError, MAX_CONTROL_FILE_BYTES, read_capped,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use super::{inspect_preset, mix_presets};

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

pub(super) const PRESET_MIX_PLAN_VERSION: u32 = 1;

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
pub(super) struct PresetMixPlanFile
{
    pub(super) version: u32,
    pub(super) picks: Vec<PresetMixPlanPick>,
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
