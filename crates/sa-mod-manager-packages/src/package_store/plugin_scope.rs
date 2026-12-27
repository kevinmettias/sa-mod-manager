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
use crate::installs::{
    ambiguous_root_error, claiming_games, matching_installs, package_matched_install,
};
use crate::plugin_operations::{OperationOwner, PluginOperation};
use crate::prelude::*;

mod file_owner;
mod recognition;

/// What the host knows about the data an operation reads.
#[derive(Clone, Copy, Debug)]
pub enum PluginScope<'a>
{
    /// The game installed at this folder. Its own package and that package's
    /// dependencies answer first, then a package that belongs to no game.
    GameRoot(&'a Path),
    /// A save file with no known game folder; its owner is found by evidence.
    SaveFile(&'a Path),
    /// An archive with no known game folder; its owner is found by evidence.
    ArchiveFile(&'a Path),
    /// An archive of the game installed at `game`.
    ArchiveOfGame { archive: &'a Path, game: &'a Path },
    /// An operation no game owns (`OperationOwner::Tool`).
    Shared,
}

impl<'a> PluginScope<'a>
{
    /// The scope of a save the user names: the game they chose with it, else
    /// the file's own evidence.
    pub fn for_save(save: &'a Path, game: Option<&'a Path>) -> Self
    {
        return game.map_or(Self::SaveFile(save), Self::GameRoot);
    }

    /// As `for_save`, for an archive.
    pub fn for_archive(archive: &'a Path, game: Option<&'a Path>) -> Self
    {
        return game.map_or(Self::ArchiveFile(archive), |game| return Self::ArchiveOfGame { archive, game });
    }
}

impl PackageSet
{
    /// This set for the game installed at `root`: its package, the packages that
    /// one depends on, and the packages no game depends on. What only other
    /// games use is left out, their shared packages included.
    pub fn for_game_root(&self, root: &Path) -> Self
    {
        let mut of_games = Vec::new();
        let mut of_none = Vec::new();
        let mut installed = Vec::new();
        for (id, package) in loaded_packages(self)
        {
            // Resolved, because an addition to a game may leave it to the game's
            // own package to say how the game is recognised.
            let resolved = self.resolved(id);
            let package = resolved.as_ref().unwrap_or(package);
            if !belongs_to_a_game(package)
            {
                of_none.push(id.to_string());
                continue;
            }
            of_games.push(id.to_string());
            if package_matched_install(package, root).is_some()
            {
                installed.push(id.to_string());
            }
        }
        let used_by_games = self.with_dependencies(of_games);
        let standalone = of_none.into_iter().filter(|id| return !used_by_games.contains(id)).collect();
        let mut kept = self.with_dependencies(installed);
        kept.extend(self.with_dependencies(standalone));
        let records =
            self.records.iter().filter(|record| return kept.contains(&record.id)).cloned().collect();
        return Self {
            records: std::sync::Arc::new(records),
            host_values: std::sync::Arc::default(),
        };
    }

    /// The packages named, and all they depend on.
    fn with_dependencies(&self, mut waiting: Vec<String>) -> BTreeSet<String>
    {
        let mut reached = BTreeSet::new();
        while let Some(id) = waiting.pop()
        {
            let depends = loaded_packages(self)
                .find(|(known, _)| return *known == id)
                .map(|(_, package)| return dependency_ids(&package.depends));
            if reached.insert(id)
            {
                waiting.extend(depends.unwrap_or_default());
            }
        }
        return reached;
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

/// How to end an ambiguity between packages that belong to no game.
const CHOOSE_PACKAGE: &str =
    "keep one of these packages, or let the game's package depend on the one to use";

/// The plugin that answers `operation` in `scope`, or `None` when no loaded
/// package has one for it.
// multi-match-resolution: scoped plugin operation resolution
pub fn resolve_operation_plugin(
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
pub fn require_operation_plugin(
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
        (_, PluginScope::GameRoot(root) | PluginScope::ArchiveOfGame { game: root, .. }) => format!(
            "no loaded package enables {feature} for the game at {}",
            root.display()
        ),
        _ => format!("no loaded package enables {feature}"),
    };
    return Err(AppError::Usage(reason));
}

/// Every plugin `packages` have for an operation, with the package that brings
/// it, for a question about neither a file nor a game. A plugin that several
/// packages share is named once.
pub fn operation_plugins(packages: &PackageSet, operation: PluginOperation) -> Vec<(String, ExternalPluginSpec)>
{
    let mut found: Vec<(String, ExternalPluginSpec)> = Vec::new();
    for (id, package) in loaded_packages(packages)
    {
        if let Some(plugin) = declared_plugin(package, operation)
            && !found.iter().any(|(_, known)| return known == plugin)
        {
            found.push((id.to_string(), plugin.clone()));
        }
    }
    return found;
}

/// The plugin for an operation of a tool that several games use. The only
/// package that ships it answers for every game. When several do, the game that
/// `near` lies in answers with its own.
// multi-match-resolution: tool plugin resolution
pub fn resolve_tool_plugin(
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
        PluginScope::GameRoot(root) => game_plugin(&packages, root, operation, None)?,
        PluginScope::ArchiveOfGame { archive, game } => game_plugin(&packages, game, operation, Some(archive))?,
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
    file: Option<&Path>,
) -> Result<Option<ExternalPluginSpec>, AppError>
{
    let matched = matching_installs(root, packages);
    if matched.len() > 1
    {
        return Err(ambiguous_root_error(root, &claiming_games(&matched)));
    }
    if let Some(plugin) = matched.first().and_then(|(package, _)| return plugin_for_file(package, operation, file))
    {
        return Ok(Some(plugin.clone()));
    }
    return single_offer(&shared_offers(packages, operation, file))
        .map_err(|owners| return ambiguous_offer_error(operation, None, &owners, CHOOSE_PACKAGE));
}

/// The plugins for `operation` in packages that belong to no game.
fn shared_offers(packages: &PackageSet, operation: PluginOperation, file: Option<&Path>) -> Vec<PluginOffer>
{
    return loaded_packages(packages)
        .filter(|(_, package)| return !belongs_to_a_game(package))
        .filter_map(|(id, package)| {
            let plugin = plugin_for_file(package, operation, file)?.clone();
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

/// The plugin a package has for `operation` on `file`. A package may read each
/// of its archive formats with a plugin of its own, and the one that claims the
/// file's extension comes first.
fn plugin_for_file<'a>(
    package: &'a LoadedPackage,
    operation: PluginOperation,
    file: Option<&Path>,
) -> Option<&'a ExternalPluginSpec>
{
    let claimed = file
        .filter(|_| return operation == PluginOperation::ArchiveFormat)
        .and_then(Path::extension)
        .and_then(|extension| return package.plugins.as_ref()?.archive_plugin(extension.to_str()?).ok()?);
    return claimed.or_else(|| return declared_plugin(package, operation));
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
