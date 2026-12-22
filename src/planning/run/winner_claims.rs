//! A profile's `winners` rules and the destinations each named winner actually provides.

use super::super::content::effective_install_roots;
use super::super::copy_journal::{
    winner_destination_key, WinnerFiles, WinnerProvides,
};
use super::{ProfileModEntry, Path, BTreeMap, BTreeSet, read_mod_config_json, ModInstallRootJson, path_from_package_root, collect_files_recursive, is_runtime_layer_file, is_save_file, install_root_destination, RootShape, should_skip_file, ProfileJson};

/// For each enabled mod a `winners` rule names, the destinations its run would
/// write ([`winner_destination_key`]s). A winner claim decides only among a
/// destination's providers: `data/*.dat -> b` must not suppress another mod's
/// copy of a file `b` does not have, which no mod would then install. This
/// mirrors what a run copies: a disabled or needs-review mod provides nothing,
/// and bootstrap roots, runtime-layer and save files, and `skip_files` are
/// left out. A winner whose files cannot be listed without extracting an
/// archive (or whose config cannot be read) is [`WinnerFiles::Unlisted`], so
/// its claims apply as written. `entries` are the mods the run deploys; a
/// winner not among them is absent and provides nothing.
pub(crate) fn winner_provided_destinations(
    entries: &[ProfileModEntry],
    game_root: &Path,
    winners: &BTreeMap<String, String>,
    skip_files: &[String],
) -> WinnerProvides
{
    let named: BTreeSet<String> = winners.values().map(|id| id.to_lowercase()).collect();
    let mut provided = BTreeMap::new();
    for entry in entries
    {
        let id = entry.id.to_lowercase();
        if !named.contains(&id)
        {
            continue;
        }
        let Ok(config) = read_mod_config_json(&entry.config) else {
            provided.insert(id, WinnerFiles::Unlisted);
            continue;
        };
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !entry.enabled || !config.enabled || config.review == Some(crate::model::ReviewState::NeedsReview)
        {
            provided.insert(id, WinnerFiles::Known(BTreeSet::new()));
            continue;
        }
        let source_root = match &config.source_root
        {
            Some(root) => root.clone(),
            None if config.package.is_dir() => config.package.clone(),
            None => {
                provided.insert(id, WinnerFiles::Unlisted);
                continue;
            }
        };
        let mut destinations = BTreeSet::new();
        for root in effective_install_roots(&config.install_roots, &entry.root_overrides)
        {
            if root.kind.eq_ignore_ascii_case("bootstrap")
            {
                continue;
            }
            let root_winner_destinations_value = root_winner_destinations(
                &root,
                WinnerRootScan {
                    source_root: &source_root,
                    game_root,
                    skip_files,
                },
            );
            destinations.extend(root_winner_destinations_value);
        }
        provided.insert(id, WinnerFiles::Known(destinations));
    }
    return provided;
}

/// The source and rules a winner-claim root scan reads.
pub(super) struct WinnerRootScan<'a>
{
    pub(super) source_root: &'a Path,
    pub(super) game_root: &'a Path,
    pub(super) skip_files: &'a [String],
}

/// The destination keys one install root contributes to a winner claim.
pub(super) fn root_winner_destinations(
    root: &ModInstallRootJson,
    scan: WinnerRootScan<'_>,
) -> BTreeSet<String>
{
    let WinnerRootScan {
        source_root,
        game_root,
        skip_files,
    } = scan;
    let Ok(source_rel) = path_from_package_root(&root.source) else {
        return BTreeSet::new();
    };
    let Ok(target_rel) = path_from_package_root(&root.target) else {
        return BTreeSet::new();
    };
    let source = source_root.join(source_rel);
    let target_root = game_root.join(target_rel);
    let single_file = source.is_file();
    let files = if single_file
    {
        vec![source.clone()]
    }
    else
    {
        collect_files_recursive(&source).unwrap_or_default()
    };
    let mut destinations = BTreeSet::new();
    for file in files
    {
        if is_runtime_layer_file(&file) || is_save_file(&file, game_root)
        {
            continue;
        }
        let destination = install_root_destination(&file, &source, &target_root, if single_file { RootShape::SingleFile } else { RootShape::Tree });
        if should_skip_file(skip_files, destination.strip_prefix(game_root).unwrap_or(&destination))
        {
            continue;
        }
        let winner_destination_key_value = winner_destination_key(&destination, game_root);
        destinations.insert(winner_destination_key_value);
    }
    return destinations;
}

/// A profile's winner claims with the destinations each named winner provides.
pub(super) struct WinnerRules<'a>
{
    pub(super) claims: &'a BTreeMap<String, String>,
    pub(super) provides: &'a WinnerProvides,
}

/// The profile's `winners` rules (target pattern → mod id), as a run reads
/// them.
pub(crate) fn profile_winners(profile: &ProfileJson) -> BTreeMap<String, String>
{
    return extract_profile_winners(&profile.extra);
}

/// Profile `winners` map: destination pattern → mod id that should win.
pub(super) fn extract_profile_winners(
    extra: &BTreeMap<String, serde_json::Value>,
) -> BTreeMap<String, String>
{
    return extra
        .get("winners")
        .and_then(serde_json::Value::as_object)
        .map(|object| {
            object
                .iter()
                .filter_map(|(pattern, winner)| {
                    winner
                        .as_str()
                        .map(|winner| (pattern.clone(), winner.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
}
