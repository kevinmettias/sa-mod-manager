//! Per-game hazards visible from a profile's content alone.

use super::{Path, AppError, indexed_mods, build_content_index, ContentEntry, discover_install_at, BTreeSet, is_deployed_by_run, IndexedMod, state_directory};

#[cfg(test)]
mod saints_row;
mod spec;
#[cfg(test)]
mod gta_v;
#[cfg(test)]
mod gta_iv;

#[cfg(test)]
pub(crate) use self::saints_row::collect_saints_row_warnings;
pub(crate) use self::spec::collect_spec_warnings;
#[cfg(test)]
pub(crate) use self::gta_v::collect_gta_v_warnings;
#[cfg(test)]
pub(crate) use self::gta_iv::collect_gta_iv_warnings;

/// How many archives a layer-order finding samples.
pub(super) const ARCHIVE_SAMPLE_LIMIT: usize = 3;

/// Adopted mods point at the live game folders; their files already are the
/// destination, so they never copy and cannot "replace" anything in a run.
/// Manager libraries also live under the game root, so the state dir is excluded.
pub(super) fn identity_mod_ids<'a>(mods: &'a [IndexedMod], game_root: &Path) -> BTreeSet<&'a str>
{
    let state = state_directory(game_root);
    return mods
        .iter()
        .filter(|indexed| {
            indexed.source_root.starts_with(game_root)
                && !indexed.source_root.starts_with(&state)
        })
        .map(|indexed| indexed.id.as_str())
        .collect();
}

/// Paths provided both in the base tree and under `update/`, where GTA IV's
/// overlay makes the `update/` copy win at runtime. Returns the winning paths.
pub(super) fn layered_overlay_conflicts(targets: &BTreeSet<String>) -> Vec<String>
{
    return layered_overlay_conflicts_with_prefix(targets, "update/");
}

/// Paths provided both in the base tree and under `prefix`, where the
/// overlay copy wins at runtime. Returns the winning paths.
pub(super) fn layered_overlay_conflicts_with_prefix(
    targets: &BTreeSet<String>,
    prefix: &str,
) -> Vec<String>
{
    let mut conflicts = Vec::new();
    if prefix.is_empty()
    {
        return conflicts;
    }
    for target in targets
    {
        if let Some(rest) = target.strip_prefix(prefix)
            && targets.contains(rest)
        {
            conflicts.push(format!("{prefix}{rest}"));
        }
    }
    conflicts.sort();
    conflicts.dedup();
    return conflicts;
}
