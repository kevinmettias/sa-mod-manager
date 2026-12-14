//! Remix one losing provider's settings into a config the profile deploys, recorded as profile patches.

use crate::planning::{
    IndexedMod, apply_line_patches, parse_preset, read_preset_document, selected_mix_patches,
};
use crate::prelude::{AppError, normalize_path};
use crate::workspace::compose::profile_mods;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use super::{
    deployed_target, deployed_text, record_preset_patch, resolve_overlay_provider, source_for,
};

/// The result of mixing one profile provider's config values into another's.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetProfileMix
{
    pub(crate) profile: String,
    pub(crate) target: String,
    /// The provider whose file the run writes (the profile winner).
    pub(crate) base_mod: String,
    /// The losing provider whose values are taken.
    pub(crate) overlay_mod: String,
    pub(crate) operations: usize,
    pub(crate) unmatched_keys: Vec<String>,
    pub(crate) unmatched_selectors: Vec<String>,
    pub(crate) applied: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MixProfilePresetRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    pub(crate) target: &'a str,
    /// The losing provider to remix from; the nearest loser when absent.
    pub(crate) overlay_mod: Option<&'a str>,
    pub(crate) selectors: &'a [String],
    pub(crate) dry_run: bool,
}

/// Remix a config the profile already deploys: take chosen settings from a
/// losing provider's copy of `target` and record them as profile patches, which
/// the run applies on top of the winner's copy. This is preset mixing for
/// ReShade/ENB and any other key=value config without writing a new file.
pub(crate) fn mix_profile_preset(
    request: MixProfilePresetRequest<'_>,
) -> Result<PresetProfileMix, AppError>
{
    let game_root = request.game_root;
    let profile = request.profile;
    let overlay_mod = request.overlay_mod;
    let selectors = request.selectors;
    let dry_run = request.dry_run;
    let target = normalize_path(request.target);
    let mods = profile_mods(game_root, profile)?;
    let deployed = deployed_target(game_root, profile, &mods, &target)?;
    let base_mod = deployed.base_mod.clone();
    let overlay_id = resolve_overlay_provider(&deployed, &target, overlay_mod)?;
    let by_id: BTreeMap<String, &IndexedMod> = mods
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let base_source = source_for(&by_id, &base_mod, &target)?;
    let overlay_source = source_for(&by_id, &overlay_id, &target)?;
    let base_text = deployed_text(game_root, profile, &target, &base_source)?;
    let overlay_text = read_preset_document(&overlay_source)?.text;
    let overlay_entries = parse_preset(&overlay_text);
    let mix = selected_mix_patches(&base_text, &overlay_entries, selectors);
        let patches = mix.patches;
        let unmatched_selectors = mix.unmatched_selectors;
    let outcome = apply_line_patches(&base_text, &patches);
    if !dry_run
    {
        for patch in &patches
        {
            record_preset_patch(game_root, profile, &target, patch)?;
        }
    }
    return Ok(PresetProfileMix {
        profile: profile.to_string(),
        target,
        base_mod,
        overlay_mod: overlay_id,
        operations: patches.len(),
        unmatched_keys: outcome.unmatched,
        unmatched_selectors,
        applied: !dry_run,
    });
}
