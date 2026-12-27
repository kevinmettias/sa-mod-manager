//! Finding the game a save or archive belongs to when no game folder is known.
//!
//! Evidence is taken in order of strength: the folder the file lies in, the
//! package rules that name such files, then the plugin's own reading of the
//! bytes. The first evidence one game alone has decides. Evidence several games
//! share only narrows the choice for the next one.

use super::recognition::{Recognition, recognise};
use super::{
    CHOOSE_GAME, CHOOSE_PACKAGE, PluginOffer, Resolution, ambiguous_offer_error, belongs_to_a_game,
    loaded_packages, plugin_for_file, shared_offers, single_offer,
};
use crate::package_store::{ExternalPluginSpec, LoadedPackage, PackageSet};
use crate::plugin_operations::PluginOperation;
use crate::save_layout::parse_save_layout;
use crate::save_matching::SaveMatcher;
use crate::prelude::*;

/// Which package rules name the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FileKind
{
    Save,
    Archive,
}

/// A loaded game whose package or dependencies implement the operation.
struct GameCandidate
{
    offer: PluginOffer,
    package: LoadedPackage,
}

/// The plugin of the game that owns `path`.
// multi-match-resolution: file owner resolution
pub(super) fn resolve(
    packages: &PackageSet,
    path: &Path,
    kind: FileKind,
    operation: PluginOperation,
) -> Result<Resolution, AppError>
{
    let path = &sa_mod_manager_foundation::names::absolute_path(path.to_path_buf());
    let mut candidates = game_candidates(packages, operation, path);
    let mut refusals = Vec::new();
    let mut narrowed = false;
    let evidence: [&dyn Fn(&[GameCandidate], &mut Vec<String>) -> Vec<usize>; 3] = [
        &|known, _| return in_nearest_folder(known, path, kind),
        &|known, _| return named_by_rules(packages, known, path, kind),
        &|known, refusals| return accepted_by_plugin(known, path, operation, refusals),
    ];
    for agrees in evidence
    {
        let kept = agrees(&candidates, &mut refusals);
        if kept.is_empty()
        {
            continue;
        }
        candidates = keep(candidates, &kept);
        narrowed = true;
        if let Ok(Some(plugin)) = single_offer(&offers_of(&candidates))
        {
            return Ok(Resolution::Plugin(plugin));
        }
    }
    if narrowed
    {
        let owners: Vec<String> =
            candidates.iter().map(|candidate| return candidate.offer.package.clone()).collect();
        return Err(ambiguous_offer_error(operation, Some(path), &owners, CHOOSE_GAME));
    }
    return shared_plugin(packages, path, operation, refusals, candidates.is_empty());
}

/// The plugin the game around `path` has for `operation`: the game installed at
/// `path` or at the nearest folder above it.
pub(super) fn enclosing_game_plugin(
    packages: &PackageSet,
    path: &Path,
    operation: PluginOperation,
) -> Result<Option<ExternalPluginSpec>, AppError>
{
    let path = sa_mod_manager_foundation::names::absolute_path(path.to_path_buf());
    let candidates = game_candidates(packages, operation, &path);
    for folder in path.ancestors()
    {
        let here: Vec<PluginOffer> = candidates
            .iter()
            .filter(|candidate| {
                // `path` itself may be a folder around the game folder.
                return is_install_root(&candidate.package, folder)
                    || (folder == path
                        && crate::installs::package_matched_install(&candidate.package, folder)
                            .is_some());
            })
            .map(|candidate| return candidate.offer.clone())
            .collect();
        if !here.is_empty()
        {
            return single_offer(&here).map_err(|owners| {
                return ambiguous_offer_error(operation, Some(&path), &owners, CHOOSE_GAME);
            });
        }
    }
    return Ok(None);
}

/// A package that belongs to no game answers only when no game does, and only
/// for a file it reads.
fn shared_plugin(
    packages: &PackageSet,
    path: &Path,
    operation: PluginOperation,
    mut refusals: Vec<String>,
    no_game_declares_it: bool,
) -> Result<Resolution, AppError>
{
    let offers = shared_offers(packages, operation, Some(path));
    if offers.is_empty() && no_game_declares_it
    {
        return Ok(Resolution::Undeclared);
    }
    let accepted: Vec<PluginOffer> = offers
        .into_iter()
        .filter(|offer| {
            return match recognise(&offer.plugin, operation, path)
            {
                Recognition::Accepted | Recognition::NotAsked => true,
                Recognition::Refused(reason) =>
                {
                    refusals.push(format!("{}: {reason}", offer.package));
                    false
                }
            };
        })
        .collect();
    return match single_offer(&accepted)
    {
        Ok(Some(plugin)) => Ok(Resolution::Plugin(plugin)),
        Ok(None) => Ok(Resolution::Unrecognised(refusals)),
        Err(owners) =>
        {
            Err(ambiguous_offer_error(operation, Some(path), &owners, CHOOSE_PACKAGE))
        }
    };
}

fn game_candidates(packages: &PackageSet, operation: PluginOperation, path: &Path) -> Vec<GameCandidate>
{
    return loaded_packages(packages)
        .filter(|(_, package)| return belongs_to_a_game(package))
        .filter_map(|(id, _)| {
            let package = packages.resolved(id)?;
            let plugin = plugin_for_file(&package, operation, Some(path))?.clone();
            let offer = PluginOffer { package: id.to_string(), plugin };
            return Some(GameCandidate { offer, package });
        })
        .collect();
}

fn offers_of(candidates: &[GameCandidate]) -> Vec<PluginOffer>
{
    return candidates.iter().map(|candidate| return candidate.offer.clone()).collect();
}

fn keep(candidates: Vec<GameCandidate>, positions: &[usize]) -> Vec<GameCandidate>
{
    return candidates
        .into_iter()
        .enumerate()
        .filter(|(position, _)| return positions.contains(position))
        .map(|(_, candidate)| return candidate)
        .collect();
}

fn positions_where(
    candidates: &[GameCandidate],
    mut agrees: impl FnMut(&GameCandidate) -> bool,
) -> Vec<usize>
{
    return candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| return agrees(candidate))
        .map(|(position, _)| return position)
        .collect();
}

/// The games whose install or save folder is the nearest one around the file.
fn in_nearest_folder(candidates: &[GameCandidate], path: &Path, kind: FileKind) -> Vec<usize>
{
    for folder in path.ancestors().skip(1)
    {
        let here = positions_where(candidates, |candidate| {
            return is_install_root(&candidate.package, folder)
                || (kind == FileKind::Save && is_save_folder(&candidate.package, folder));
        });
        if !here.is_empty()
        {
            return here;
        }
    }
    return Vec::new();
}

fn is_install_root(package: &LoadedPackage, folder: &Path) -> bool
{
    // A wrapper folder matches through the game folder inside it. The file is
    // then owned only when it lies in that inner folder, which is itself one of
    // the folders around it.
    return crate::installs::package_matched_install(package, folder)
        .is_some_and(|(root, _)| return root == folder);
}

/// Whether `folder` ends with one of the save folders the package declares. The
/// folder's place under the user's profile does not matter, so a backup of the
/// save folder counts as well.
fn is_save_folder(package: &LoadedPackage, folder: &Path) -> bool
{
    let Some(saves) = &package.saves else
    {
        return false;
    };
    let steam = saves
        .steam_app_id
        .iter()
        .map(|app_id| return vec![app_id.clone(), "remote".to_string()]);
    return saves
        .documents_folders
        .iter()
        .cloned()
        .chain(saves.variant_documents_folders.iter().flat_map(|(_, folders)| folders.clone()))
        .chain(saves.local_app_data_folder.clone())
        .chain(steam)
        .any(|segments| return ends_with_segments(folder, &segments));
}

fn ends_with_segments(folder: &Path, segments: &[String]) -> bool
{
    if segments.is_empty()
    {
        return false;
    }
    let mut parts = folder.components().rev();
    return segments.iter().rev().all(|segment| {
        return parts
            .next()
            .and_then(|part| return part.as_os_str().to_str())
            .is_some_and(|part| return part.eq_ignore_ascii_case(segment));
    });
}

/// The games whose package rules name such a file.
fn named_by_rules(
    packages: &PackageSet,
    candidates: &[GameCandidate],
    path: &Path,
    kind: FileKind,
) -> Vec<usize>
{
    let Some(name) = path.file_name().and_then(OsStr::to_str) else
    {
        return Vec::new();
    };
    return positions_where(candidates, |candidate| {
        return match kind
        {
            FileKind::Save =>
            {
                matches_save_rules(candidate, path, name)
                    || matches_save_layout(packages, candidate, path, name)
            }
            FileKind::Archive => matches_archive_extension(&candidate.package, path),
        };
    });
}

/// A broken strategy plugin of one game must not hide another game's file, so
/// its failure is logged and leaves that game without this evidence.
fn matches_save_rules(candidate: &GameCandidate, path: &Path, name: &str) -> bool
{
    let Some(spec) = &candidate.package.saves else
    {
        return false;
    };
    let folder = sa_mod_manager_foundation::names::containing_directory(path);
    let verdict = SaveMatcher::resolve(spec)
        .and_then(|matcher| return matcher.matches_file_name(folder, name));
    return verdict.unwrap_or_else(|error| {
        log_warn!("save rules of package `{}`: {error}", candidate.offer.package);
        return false;
    });
}

/// Whether a save layout of the game describes the file: its own, or that of a
/// package it depends on.
fn matches_save_layout(
    packages: &PackageSet,
    candidate: &GameCandidate,
    path: &Path,
    name: &str,
) -> bool
{
    let Ok(size) = fs::metadata(path).map(|metadata| return metadata.len()) else
    {
        return false;
    };
    let of_game = packages.with_dependencies(vec![candidate.offer.package.clone()]);
    return packages
        .records()
        .iter()
        .filter(|record| return of_game.contains(&record.id))
        .filter_map(|record| return fs::read_to_string(record.directory.join("save-layout.toml")).ok())
        .filter_map(|text| return parse_save_layout(&text).ok())
        .any(|layout| return layout.match_file(name, size).is_some());
}

fn matches_archive_extension(package: &LoadedPackage, path: &Path) -> bool
{
    let Some(extension) = path.extension().and_then(OsStr::to_str) else
    {
        return false;
    };
    return package.compatibility.as_ref().is_some_and(|compatibility| {
        return compatibility
            .content
            .archive_extensions
            .iter()
            .any(|known| return known.eq_ignore_ascii_case(extension));
    });
}

/// The games whose plugin reads the file.
fn accepted_by_plugin(
    candidates: &[GameCandidate],
    path: &Path,
    operation: PluginOperation,
    refusals: &mut Vec<String>,
) -> Vec<usize>
{
    return positions_where(candidates, |candidate| {
        return match recognise(&candidate.offer.plugin, operation, path)
        {
            Recognition::Accepted => true,
            Recognition::NotAsked => false,
            Recognition::Refused(reason) =>
            {
                refusals.push(format!("{}: {reason}", candidate.offer.package));
                false
            }
        };
    });
}
