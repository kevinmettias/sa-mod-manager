//! Apply an ordered recipe of losing providers to one deployed config, each pick seeing the previous ones.

use crate::planning::{
    IndexedMod, LinePatch, PresetMixPlanPick, apply_line_patches, parse_preset,
    read_preset_document, selected_mix_patches,
};
use crate::prelude::{AppError, normalize_path};
use crate::workspace::compose::profile_mods;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use super::{
    deployed_target, deployed_text, record_preset_patch, resolve_overlay_provider, source_for,
};

/// Apply an ordered recipe of losing providers to one config the profile
/// deploys. Each pick sees the result of the previous ones, exactly like
/// `preset mix-plan`, but contributes `set-key` profile patches instead of a
/// new file — multi-source ReShade/ENB remixing recorded in one pass.
pub(crate) fn mix_profile_preset_plan(
    request: MixProfilePresetPlanRequest<'_>,
) -> Result<PresetProfileMixPlan, AppError>
{
    if request.picks.is_empty()
    {
        return Err(AppError::Usage(
            "preset mix-profile plan has no picks".to_string(),
        ));
    }
    let target = normalize_path(request.target);
    let mods = profile_mods(request.game_root, request.profile)?;
    let deployed = deployed_target(request.game_root, request.profile, &mods, &target)?;
    let base_mod = deployed.base_mod.clone();
    let by_id: BTreeMap<String, &IndexedMod> = mods
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let base_source = source_for(&by_id, &base_mod, &target)?;
    let mut text = deployed_text(request.game_root, request.profile, &target, &base_source)?;
    let mut recipes = Vec::new();
    let mut recorded: Vec<LinePatch> = Vec::new();
    for pick in request.picks
    {
        let overlay_id = resolve_overlay_provider(&deployed, &target, Some(&pick.from))?;
        let overlay_source = source_for(&by_id, &overlay_id, &target)?;
        let overlay_text = read_preset_document(&overlay_source)?.text;
        let overlay_entries = parse_preset(&overlay_text);
        let mix = selected_mix_patches(&text, &overlay_entries, &pick.only);
        let patches = mix.patches;
        let unmatched_selectors = mix.unmatched_selectors;
        let outcome = apply_line_patches(&text, &patches);
        text = outcome.text;
        recipes.push(PresetProfileMixPickReport {
            overlay_mod: overlay_id,
            operations: patches.len(),
            unmatched_keys: outcome.unmatched,
            unmatched_selectors,
        });
        recorded.extend(patches);
    }
    if !request.dry_run
    {
        for patch in &recorded
        {
            record_preset_patch(request.game_root, request.profile, &target, patch)?;
        }
    }
    let operations = recorded.len();
    return Ok(PresetProfileMixPlan {
        profile: request.profile.to_string(),
        target,
        base_mod,
        picks: recipes,
        operations,
        applied: !request.dry_run,
    });
}

/// One pick's contribution in a profile mix plan.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetProfileMixPickReport
{
    pub(crate) overlay_mod: String,
    pub(crate) operations: usize,
    pub(crate) unmatched_keys: Vec<String>,
    pub(crate) unmatched_selectors: Vec<String>,
}

/// The outcome of a multi-provider remix of one deployed config.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetProfileMixPlan
{
    pub(crate) profile: String,
    pub(crate) target: String,
    pub(crate) base_mod: String,
    pub(crate) picks: Vec<PresetProfileMixPickReport>,
    pub(crate) operations: usize,
    pub(crate) applied: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MixProfilePresetPlanRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    pub(crate) target: &'a str,
    pub(crate) picks: &'a [PresetMixPlanPick],
    pub(crate) dry_run: bool,
}
