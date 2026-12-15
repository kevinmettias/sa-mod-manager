//! Assets two or more `ModLoader` folders both provide, with the runtime winner decided by folder priority.

use super::{Serialize, ContentEntry, ModLoaderPriorities, BTreeMap, BTreeSet, modloader_virtual_asset, modloader_folder, is_reserved_modloader_folder};

pub(in crate::planning::content) const CONFLICT_MIN_CONTENDERS: usize = 2;

/// A game asset that two or more ModLoader mod folders both provide. Because
/// ModLoader sandboxes each mod in its own `modloader/<folder>/`, these files
/// never collide on disk — the manager's content index sees distinct targets —
/// yet at runtime ModLoader makes them fight over the same underlying resource,
/// resolved by folder *priority*, not by profile load order or copy sequence.
/// This is the conflict class the plain target-keyed index cannot see.
#[derive(Clone, Debug, Serialize)]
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

pub(in crate::planning::content) const MERGEABLE: &[&str] = &[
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
    return MERGEABLE.contains(&name.as_str());
}

/// One folder contending for a shared ModLoader asset, with the priority
/// ModLoader will apply it at.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ModLoaderContender
{
    pub(crate) folder: String,
    pub(crate) priority: i32,
}

/// Find the assets that two or more distinct ModLoader folders both provide,
/// with the runtime winner decided by ModLoader priority. `entries` should be
/// the `ContentCategory::ModLoader` slice; `priorities` is the parsed
/// `modloader.ini` (default priorities are assumed when absent).
pub(crate) fn modloader_conflicts(
    entries: &[&ContentEntry],
    priorities: &ModLoaderPriorities,
) -> Vec<ModLoaderConflict>
{
    // asset -> set of contending folders.
    let mut by_asset: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in entries
    {
        let (Some(asset), folder) = (
            modloader_virtual_asset(&entry.target),
            modloader_folder(&entry.target),
        ) else {
            continue;
        };
        if is_reserved_modloader_folder(&folder)
        {
            continue;
        }
        // ModLoader never loads a readme, licence or manual: two mods that
        // each ship one do not contend for it.
        if crate::workspace::is_documentation_target(&entry.target)
        {
            continue;
        }
        by_asset.entry(asset).or_default().insert(folder);
    }

    let mut conflicts = Vec::new();
    for (asset, folders) in by_asset
    {
        if folders.len() < CONFLICT_MIN_CONTENDERS
        {
            continue;
        }
        let mut contenders: Vec<ModLoaderContender> = folders
            .into_iter()
            .map(|folder| {
                let priority = priorities.for_folder(&folder);
                ModLoaderContender { folder, priority }
            })
            .collect();
        // Highest priority wins; ties fall back to folder name so the display is
        // stable even where ModLoader's own tie-break is unspecified.
        contenders.sort_by(|left, right| {
            right.priority
                .cmp(&left.priority)
                .then_with(|| left.folder.cmp(&right.folder))
        });
        let ambiguous = matches!(
            contenders.as_slice(),
            [first, second, ..] if second.priority == first.priority
        );
        let mergeable = is_mergeable_game_resource_file(&asset);
        conflicts.push(ModLoaderConflict {
            asset,
            contenders,
            ambiguous,
            mergeable,
        });
    }
    return conflicts;
}
