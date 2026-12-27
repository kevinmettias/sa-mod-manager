//! Which loaded package's plugin answers an operation.
//!
//! Packages for several games are loaded side by side, and each may ship its
//! own save codec, archive reader or doctor. An operation a game owns is
//! therefore resolved for a game folder or for a file, and never answered by
//! another game's plugin. Only the operations of tools that several games use
//! resolve without either.

use super::{
    ExternalPluginSpec, LoadedPackage, PackageOutcome, PackageSet, dependency_ids,
    platform_packages, same_plugin,
};
use crate::capabilities::installs::{
    ambiguous_root_error, claiming_games, matching_installs, package_matched_install,
};
use crate::capabilities::plugin_operations::{OperationOwner, PluginOperation};
use crate::prelude::*;

mod file_owner;
mod recognition;

/// What the host knows about the data an operation reads.
#[derive(Clone, Copy, Debug)]
pub(crate) enum PluginScope<'a>
{
    /// The game installed at this folder. Its own package and that package's
    /// dependencies answer first, then a package that belongs to no game.
    GameRoot(&'a Path),
    /// A save file with no known game folder; its owner is found by evidence.
    SaveFile(&'a Path),
    /// An archive with no known game folder; its owner is found by evidence.
    ArchiveFile(&'a Path),
    /// An operation no game owns (`OperationOwner::Tool`).
    Shared,
}

impl<'a> PluginScope<'a>
{
    /// The scope of a save the user names: the game they chose with it, else
    /// the file's own evidence.
    pub(crate) fn for_save(save: &'a Path, game: Option<&'a Path>) -> Self
    {
        return game.map_or(Self::SaveFile(save), Self::GameRoot);
    }

    /// As `for_save`, for an archive.
    pub(crate) fn for_archive(archive: &'a Path, game: Option<&'a Path>) -> Self
    {
        return game.map_or(Self::ArchiveFile(archive), Self::GameRoot);
    }
}

impl PackageSet
{
    /// This set without the packages of other games than the one installed at
    /// `root`: its package, everything that depends on, and the packages that
    /// belong to no game.
    pub(crate) fn for_game_root(&self, root: &Path) -> Self
    {
        let mut kept: BTreeSet<String> = BTreeSet::new();
        let mut waiting: Vec<String> = loaded_packages(self)
            .filter(|(id, package)| {
                return !belongs_to_a_game(package)
                    || self.resolved(id).is_some_and(|resolved| {
                        return package_matched_install(&resolved, root).is_some();
                    });
            })
            .map(|(id, _)| return id.to_string())
            .collect();
        while let Some(id) = waiting.pop()
        {
            if !kept.insert(id.clone())
            {
                continue;
            }
            let depends = loaded_packages(self)
                .find(|(known, _)| return *known == id)
                .map(|(_, package)| return dependency_ids(&package.depends));
            waiting.extend(depends.unwrap_or_default());
        }
        let records =
            self.records.iter().filter(|record| return kept.contains(&record.id)).cloned().collect();
        return Self {
            records: std::sync::Arc::new(records),
            host_values: std::sync::Arc::default(),
        };
    }
}

/// What the loaded packages say about one operation in one scope.
enum Resolution
{
    Plugin(ExternalPluginSpec),
    /// Packages declare the operation, but none recognised the file. Each entry
    /// is one package's reason.
    Unrecognised(Vec<String>),
    Undeclared,
}

/// One package's plugin for an operation.
#[derive(Clone, Debug)]
struct PluginOffer
{
    package: String,
    plugin: ExternalPluginSpec,
}

/// How to end an ambiguity the user can settle by naming the game.
const CHOOSE_GAME: &str = "pass `--game <game folder>` to name the game it belongs to";

/// As `CHOOSE_GAME`, where no file is involved.
const NAME_GAME: &str = "pass `--game <game folder>` to name the game to ask about";

/// How to end an ambiguity between packages that belong to no game.
const CHOOSE_PACKAGE: &str =
    "keep one of these packages, or let the game's package depend on the one to use";

/// The plugin that answers `operation` in `scope`, or `None` when no loaded
/// package has one for it.
// multi-match-resolution: scoped plugin operation resolution
pub(crate) fn resolve_operation_plugin(
    scope: PluginScope<'_>,
    operation: PluginOperation,
) -> Result<Option<ExternalPluginSpec>, AppError>
{
    return match resolve_in_scope(scope, operation)?
    {
        Resolution::Plugin(plugin) => Ok(Some(plugin)),
        Resolution::Unrecognised(_) | Resolution::Undeclared => Ok(None),
    };
}

/// As `resolve_operation_plugin`, refusing when no package answers. `feature`
/// names what the packages were asked for ("the save codec plugin").
pub(crate) fn require_operation_plugin(
    scope: PluginScope<'_>,
    operation: PluginOperation,
    feature: &str,
) -> Result<ExternalPluginSpec, AppError>
{
    let reason = match (resolve_in_scope(scope, operation)?, scope)
    {
        (Resolution::Plugin(plugin), _) => return Ok(plugin),
        (
            Resolution::Unrecognised(reasons),
            PluginScope::SaveFile(path) | PluginScope::ArchiveFile(path),
        ) =>
        {
            let mut text = format!(
                "no loaded package with {feature} recognises {}",
                path.display()
            );
            if !reasons.is_empty()
            {
                text.push_str(&format!(" ({})", reasons.join("; ")));
            }
            format!("{text}; {CHOOSE_GAME}")
        }
        (_, PluginScope::GameRoot(root)) => format!(
            "no loaded package enables {feature} for the game at {}",
            root.display()
        ),
        _ => format!("no loaded package enables {feature}"),
    };
    return Err(AppError::Usage(reason));
}

/// The plugin for a question about neither a file nor a game, such as what a
/// codec offers. Only a single loaded package that has one answers.
// multi-match-resolution: sole plugin resolution
pub(crate) fn sole_operation_plugin(
    operation: PluginOperation,
    feature: &str,
) -> Result<ExternalPluginSpec, AppError>
{
    let packages = platform_packages().unwrap_or_default();
    let offers: Vec<PluginOffer> = loaded_packages(&packages)
        .filter_map(|(id, package)| {
            let plugin = declared_plugin(package, operation)?.clone();
            return Some(PluginOffer { package: id.to_string(), plugin });
        })
        .collect();
    return single_offer(&offers)
        .map_err(|owners| return ambiguous_offer_error(operation, None, &owners, NAME_GAME))?
        .ok_or_else(|| return AppError::Usage(format!("no loaded package enables {feature}")));
}

/// The plugin for an operation of a tool that several games use. The only
/// package that ships it answers for every game. When several do, the game that
/// `near` lies in answers with its own.
// multi-match-resolution: tool plugin resolution
pub(crate) fn resolve_tool_plugin(
    near: Option<&Path>,
    operation: PluginOperation,
) -> Result<Option<ExternalPluginSpec>, AppError>
{
    if operation.owner() != OperationOwner::Tool
    {
        return Err(AppError::Tool(format!(
            "plugin operation `{operation}` belongs to one game; it must be resolved for a game folder or a file"
        )));
    }
    let Some(packages) = platform_packages() else
    {
        return Ok(None);
    };
    let offers: Vec<(PluginOffer, bool)> = loaded_packages(&packages)
        .filter_map(|(id, package)| {
            let plugin = declared_plugin(package, operation)?.clone();
            let offer = PluginOffer { package: id.to_string(), plugin };
            return Some((offer, belongs_to_a_game(package)));
        })
        .collect();
    let all: Vec<PluginOffer> = offers.iter().map(|(offer, _)| offer.clone()).collect();
    if let Ok(plugin) = single_offer(&all)
    {
        return Ok(plugin);
    }
    if let Some(path) = near
        && let Some(plugin) = file_owner::enclosing_game_plugin(&packages, path, operation)?
    {
        return Ok(Some(plugin));
    }
    let shared: Vec<PluginOffer> = offers
        .into_iter()
        .filter_map(|(offer, of_a_game)| return (!of_a_game).then_some(offer))
        .collect();
    let candidates = if shared.is_empty() { all } else { shared };
    return single_offer(&candidates)
        .map_err(|owners| return ambiguous_offer_error(operation, None, &owners, CHOOSE_PACKAGE));
}

fn resolve_in_scope(
    scope: PluginScope<'_>,
    operation: PluginOperation,
) -> Result<Resolution, AppError>
{
    let Some(packages) = platform_packages() else
    {
        return Ok(Resolution::Undeclared);
    };
    let plugin = match scope
    {
        PluginScope::GameRoot(root) => game_plugin(&packages, root, operation)?,
        PluginScope::Shared => resolve_tool_plugin(None, operation)?,
        PluginScope::SaveFile(path) =>
        {
            return file_owner::resolve(&packages, path, file_owner::FileKind::Save, operation);
        }
        PluginScope::ArchiveFile(path) =>
        {
            return file_owner::resolve(&packages, path, file_owner::FileKind::Archive, operation);
        }
    };
    return Ok(plugin.map_or(Resolution::Undeclared, Resolution::Plugin));
}

fn game_plugin(
    packages: &PackageSet,
    root: &Path,
    operation: PluginOperation,
) -> Result<Option<ExternalPluginSpec>, AppError>
{
    let matched = matching_installs(root, packages);
    if matched.len() > 1
    {
        return Err(ambiguous_root_error(root, &claiming_games(&matched)));
    }
    if let Some(plugin) = matched.first().and_then(|(package, _)| return declared_plugin(package, operation))
    {
        return Ok(Some(plugin.clone()));
    }
    return single_offer(&shared_offers(packages, operation))
        .map_err(|owners| return ambiguous_offer_error(operation, None, &owners, CHOOSE_PACKAGE));
}

/// The plugins for `operation` in packages that belong to no game.
fn shared_offers(packages: &PackageSet, operation: PluginOperation) -> Vec<PluginOffer>
{
    return loaded_packages(packages)
        .filter(|(_, package)| return !belongs_to_a_game(package))
        .filter_map(|(id, package)| {
            let plugin = declared_plugin(package, operation)?.clone();
            return Some(PluginOffer { package: id.to_string(), plugin });
        })
        .collect();
}

fn loaded_packages(packages: &PackageSet) -> impl Iterator<Item = (&str, &LoadedPackage)>
{
    return packages.records().iter().filter_map(|record| {
        return match &record.outcome
        {
            PackageOutcome::Loaded(package) => Some((record.id.as_str(), package)),
            _ => None,
        };
    });
}

fn declared_plugin(
    package: &LoadedPackage,
    operation: PluginOperation,
) -> Option<&ExternalPluginSpec>
{
    return package
        .plugins
        .as_ref()?
        .plugins
        .iter()
        .find(|plugin| return plugin.declares_operation(operation));
}

/// Whether a package describes a game of its own, rather than data or tools
/// other packages build on. A shared package may still declare a `discovery`
/// file (loader names), but it names no game executable there.
pub(super) fn belongs_to_a_game(package: &LoadedPackage) -> bool
{
    return package.metadata.is_some()
        || package
            .discovery
            .as_ref()
            .is_some_and(|discovery| return !discovery.executables.is_empty())
        || declared_plugin(package, PluginOperation::DiscoverInstall).is_some();
}

/// The one plugin offered, `None` for no offer, or the packages that offer
/// different ones. Packages that share a dependency offer the same plugin.
fn single_offer(offers: &[PluginOffer]) -> Result<Option<ExternalPluginSpec>, Vec<String>>
{
    let Some(first) = offers.first() else
    {
        return Ok(None);
    };
    if offers.iter().all(|offer| return same_plugin(&first.plugin, &offer.plugin))
    {
        return Ok(Some(first.plugin.clone()));
    }
    return Err(offers.iter().map(|offer| return offer.package.clone()).collect());
}

fn ambiguous_offer_error(
    operation: PluginOperation,
    file: Option<&Path>,
    owners: &[String],
    choice: &str,
) -> AppError
{
    let subject = file.map_or_else(String::new, |path| return format!(" for {}", path.display()));
    return AppError::Usage(format!(
        "plugin operation `{operation}` is ambiguous{subject}: more than one loaded package answers it ({}); {choice}",
        owners.join(", ")
    ));
}

#[cfg(test)]
mod tests;
