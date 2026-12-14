//! Settings that differ between a deployed config's winner and a losing provider's copy.

use crate::planning::{IndexedMod, parse_preset, read_preset_document};
use crate::prelude::{AppError, normalize_path};
use crate::workspace::compose::profile_mods;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use super::{deployed_target, deployed_text, resolve_overlay_provider, source_for};

/// Settings that differ between a deployed config's winner and a losing
/// provider's copy — the inspect-before-mixing counterpart of
/// `mix_profile_preset`.
pub(crate) fn diff_profile_preset(
    request: PresetProfileDiffRequest<'_>,
) -> Result<PresetProfileDifference, AppError>
{
    let game_root = request.game_root;
    let mods = profile_mods(game_root, request.profile)?;
    let target = normalize_path(request.target);
    let deployed = deployed_target(game_root, request.profile, &mods, &target)?;
    let base_mod = deployed.base_mod.clone();
    let overlay_mod = resolve_overlay_provider(&deployed, &target, request.overlay_mod)?;
    let by_id: BTreeMap<String, &IndexedMod> = mods
        .iter()
        .map(|indexed| (indexed.id.to_ascii_lowercase(), indexed))
        .collect();
    let base_source = source_for(&by_id, &base_mod, &target)?;
    let overlay_source = source_for(&by_id, &overlay_mod, &target)?;
    let base_text = deployed_text(game_root, request.profile, &target, &base_source)?;
    let overlay_text = read_preset_document(&overlay_source)?.text;
    let overlay_entries = parse_preset(&overlay_text);
    return Ok(PresetProfileDifference {
        target,
        base_mod,
        overlay_mod,
        differences: crate::planning::diff_presets(&base_text, &overlay_entries),
    });
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PresetProfileDiffRequest<'a>
{
    pub(crate) game_root: &'a Path,
    pub(crate) profile: &'a str,
    pub(crate) target: &'a str,
    /// The losing provider to compare against; the nearest loser when absent.
    pub(crate) overlay_mod: Option<&'a str>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct PresetProfileDifference
{
    pub(crate) target: String,
    /// The provider whose file the run writes (the profile winner).
    pub(crate) base_mod: String,
    pub(crate) overlay_mod: String,
    pub(crate) differences: Vec<crate::planning::PresetDifference>,
}
