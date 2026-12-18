//! The content targets a profile offers to compose from, filtered by asset family, name pattern and providing mod.

use crate::planning::{
    build_content_index, is_winner_pattern_match,
};
use crate::prelude::{
    AppError, GameAdapterId,
};
use crate::game::GameContext;
use serde::Serialize;
use std::path::Path;
use super::profile_mods;

/// The asset family of a target path, as the loaded package or adapter defines it.
pub(super) fn target_family<'a>(
    context: &'a GameContext,
    adapter: Option<GameAdapterId>,
    target: &str,
) -> Option<&'a str>
{
    let extension = target.rsplit('.').next().unwrap_or("");
    return context.asset_family(adapter, extension);
}

/// One content target available to compose from, with its providers.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ProfileAsset
{
    pub(crate) target: String,
    /// In load order; the last provider is the winner.
    pub(crate) providers: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) family: Option<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AssetFilter<'a>
{
    /// Adapter asset family (`texture`, `model`).
    pub(crate) family: Option<&'a str>,
    /// Target name pattern.
    pub(crate) pattern: Option<&'a str>,
    /// Only targets this mod provides.
    pub(crate) from_mod: Option<&'a str>,
}

/// List the profile's content targets (what a run would write), optionally
/// filtered by an adapter asset family, a name pattern and a providing mod —
/// the inventory a user picks assets from before composing.
pub(crate) fn list_profile_assets(
    game_root: &Path,
    profile: &str,
    filter: AssetFilter<'_>,
) -> Result<Vec<ProfileAsset>, AppError>
{
    let family = filter.family;
    let pattern = filter.pattern;
    let from_mod = filter.from_mod;
    let mods = profile_mods(game_root, profile)?;
    let index = build_content_index(&mods);
    let context = GameContext::resolve(game_root);
    let adapter = context.adapter();
    if family.is_some() && adapter.is_none() && context.compatibility().is_none()
    {
        return Err(AppError::Usage(
            "asset families need a detected game install (no adapter found)".to_string(),
        ));
    }
    let mut assets = Vec::new();
    for entry in &index.entries
    {
        let entry_family = target_family(&context, adapter, &entry.target)
            .map(str::to_string);
        if let Some(wanted) = family
            && entry_family.as_deref() != Some(wanted)
        {
            continue;
        }
        if let Some(pattern) = pattern
            && !is_winner_pattern_match(pattern, &entry.target)
        {
            continue;
        }
        if let Some(from_mod) = from_mod
            && !entry
                .providers
                .iter()
                .any(|provider| provider.eq_ignore_ascii_case(from_mod))
        {
            continue;
        }
        assets.push(ProfileAsset {
            target: entry.target.clone(),
            providers: entry.providers.clone(),
            family: entry_family,
        });
    }
    assets.sort_by(|left, right| left.target.cmp(&right.target));
    return Ok(assets);
}
