
// --- ModLoader cross-folder conflicts -------------------------------------

/// A game asset that two or more ModLoader mod folders both provide. Because
/// ModLoader sandboxes each mod in its own `modloader/<folder>/`, these files
/// never collide on disk — the manager's content index sees distinct targets —
/// yet at runtime ModLoader makes them fight over the same underlying resource,
/// resolved by folder *priority*, not by profile load order or copy sequence.
/// This is the conflict class the plain target-keyed index cannot see.
#[derive(Clone, Debug)]
pub(crate) struct ModLoaderConflict
{
    /// The shared virtual asset (e.g. `infernus.dff`, `data/handling.cfg`).
    pub(crate) asset: String,
    /// Every contending folder with its ModLoader priority, ordered so the
    /// runtime winner (highest priority, ties by folder name) is first.
    pub(crate) contenders: Vec<ModLoaderContender>,
    /// True when the top two contenders share a priority, so ModLoader's winner
    /// is decided by an unspecified tie-break — the user should set distinct
    /// priorities to make the outcome deterministic.
    pub(crate) ambiguous: bool,
    /// True when this is a data file ModLoader **merges** entry-by-entry
    /// (handling.cfg, *.ide, carcols…). Then two mods only truly collide on
    /// overlapping entries (same vehicle/model id); everything else combines — so
    /// this is a soft conflict, not winner-take-all. False for override-only files
    /// (models, textures, .ipl, timecyc…), where the highest-priority folder wins
    /// the whole file.
    pub(crate) mergeable: bool,
}

impl ModLoaderConflict
{
    /// The folder ModLoader will let win this asset at runtime.
    pub(crate) fn winner(&self) -> &str
    {
        return self.contenders
            .first()
            .map(|contender| contender.folder.as_str())
            .unwrap_or("");
    }
}

/// Whether a file is one ModLoader's std.data merges line-by-line, so two mods
/// providing it only collide on entries sharing a key rather than the whole file.
/// An allowlist taken from the std.data trait registrations (AddMerger); anything
/// not listed — including override-only data like timecyc/popcycle/fonts/clothes
/// and all `.ipl`/`.zon` — is treated as winner-take-all.
pub(crate) fn is_mergeable_game_resource_file(target: &str) -> bool
{
    let name = target
        .rsplit('/')
        .next()
        .unwrap_or(target)
        .to_ascii_lowercase();
    // Every IDE is merged by model id.
    if name.ends_with(".ide")
    {
        return true;
    }
    const MERGEABLE: &[&str] = &[
        "handling.cfg",
        "carcols.dat",
        "carmods.dat",
        "weapon.dat",
        "water.dat",
        "plants.dat",
        "melee.dat",
        "object.dat",
        "surface.dat",
        "surfinfo.dat",
        "surfaud.dat",
        "particle.cfg",
        "procobj.dat",
        "stream.ini",
        "ped.dat",
        "pedstats.dat",
        "statdisp.dat",
        "shopping.dat",
        "cargrp.dat",
        "pedgrp.dat",
        "ar_stats.dat",
        "animgrp.dat",
        "fistfite.dat",
        "gta.dat",
        "default.dat",
    ];
    return MERGEABLE.contains(&name.as_str());
}

/// ModLoader-reserved folder names inside `modloader/` — its own state, never a
/// user mod. Dot-prefixed entries are skipped by ModLoader's own scan, so a
/// folder like `.data` or `.profiles` must never be treated as a mod.
fn is_reserved_modloader_folder(folder: &str) -> bool
{
    return folder.starts_with('.') || folder == "(root)";
}

/// One folder contending for a shared ModLoader asset, with the priority
/// ModLoader will apply it at.
#[derive(Clone, Debug)]
pub(crate) struct ModLoaderContender
{
    pub(crate) folder: String,
    pub(crate) priority: i32,
}

/// Reduce a ModLoader target to the virtual asset ModLoader actually resolves it
/// to, so two mods in different sandbox folders can be compared. Strips the
/// `modloader/<folder>/` prefix and any `*.img` archive-container segment
/// (loose `infernus.dff` and `gta3.img/infernus.dff` inject the same resource).
/// Streamed model/texture/collision/anim assets are keyed by base name, since
/// ModLoader streams those by resource name regardless of subfolder; everything
/// else keeps its relative path to avoid false collisions on generic names.
pub(crate) fn modloader_virtual_asset(target: &str) -> Option<String>
{
    let mut segments = target.split('/');
    // Advance to the segment right after the `modloader` root segment.
    let mut found_root = false;
    let mut rest: Vec<&str> = Vec::new();
    for segment in segments.by_ref()
    {
        if !found_root
        {
            if segment.eq_ignore_ascii_case("modloader")
            {
                found_root = true;
            }
            continue;
        }
        rest.push(segment);
    }
    if !found_root || rest.len() < SANDBOXED_ASSET_MIN_SEGMENTS
    {
        // Not under a named sandbox folder (rest = [folder, file...]) — nothing
        // to compare across mods.
        return None;
    }
    // Drop the sandbox folder itself, then any archive-container segments.
    let tail: Vec<&str> = rest[1..]
        .iter()
        .copied()
        .filter(|segment| !segment.to_ascii_lowercase().ends_with(".img"))
        .collect();
    let name = tail.last()?.to_ascii_lowercase();
    if name.is_empty()
    {
        return None;
    }
    return if is_streamed_by_name(&name)
    {
        Some(name)
    }
    else
    {
        Some(tail.join("/").to_ascii_lowercase())
    };
}
