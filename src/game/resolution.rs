// check-test-coverage: allow-untested The resolution cases are exercised together by the resolution tests through `resolve_game_at`.
//! Resolving an install root to a game: a compiled adapter, an external package's game, an ambiguity, or nothing.

use super::{GameAdapterId, GameId};
use crate::capabilities::package_store::{PackageOutcome, PackageSet};
use crate::prelude::{Path, PathBuf, Serialize, fs};

/// The four ways a game root resolves. `MissingAdapter` is a game a loaded
/// package declares but this binary has no compiled adapter for; it is never
/// silently treated as another game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum GameResolution
{
    Resolved(GameAdapterId),
    Ambiguous(Vec<GameId>),
    MissingAdapter(GameId),
    Unknown,
}

/// Resolve the game at `root` using the compiled adapters and the loaded
/// package registry. Compiled matches and external package discovery both
/// count; more than one match is reported as ambiguous.
pub(crate) fn resolve_game_at(root: &Path, packages: &PackageSet) -> GameResolution
{
    let compiled = super::discovery::matching_installs(root);
    let mut matched_compiled: Vec<GameAdapterId> = Vec::new();
    for install in &compiled
    {
        if !matched_compiled.contains(&install.adapter)
        {
            matched_compiled.push(install.adapter);
        }
    }
    let mut missing: Vec<GameId> = Vec::new();
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if package.adapter.is_some()
        {
            continue;
        }
        let Some(discovery) = &package.discovery else
        {
            continue;
        };
        if discovery.matches_root(root) && !missing.contains(&package.game)
        {
            missing.push(package.game.clone());
        }
    }
    if matched_compiled.len() == 1 && missing.is_empty()
    {
        return GameResolution::Resolved(matched_compiled[0]);
    }
    if matched_compiled.is_empty() && missing.len() == 1
    {
        return GameResolution::MissingAdapter(missing[0].clone());
    }
    let mut ambiguous: Vec<GameId> = matched_compiled
        .into_iter()
        .map(GameId::from_adapter)
        .collect();
    for game in missing
    {
        if !ambiguous.contains(&game)
        {
            ambiguous.push(game);
        }
    }
    if ambiguous.is_empty()
    {
        return GameResolution::Unknown;
    }
    return GameResolution::Ambiguous(ambiguous);
}

/// Loaded external packages whose discovery spec claims `root`. Empty when a
/// compiled adapter claims the root or no package matches.
fn external_packages_for_root(root: &Path) -> Vec<crate::capabilities::package_store::LoadedPackage>
{
    if super::discover_install_at(root).is_some()
    {
        return Vec::new();
    }
    let Ok(package_roots) = crate::capabilities::platform_package_roots() else
    {
        return Vec::new();
    };
    let Ok(packages) = crate::capabilities::load_packages(&package_roots) else
    {
        return Vec::new();
    };
    let mut matching = Vec::new();
    for record in packages.records()
    {
        let PackageOutcome::Loaded(package) = &record.outcome else
        {
            continue;
        };
        if package.adapter.is_some()
        {
            continue;
        }
        let Some(discovery) = &package.discovery else
        {
            continue;
        };
        if discovery.matches_root(root)
        {
            matching.push(package.clone());
        }
    }
    return matching;
}

/// Whether `root` is a game install this manager can recognize: a compiled
/// adapter match or a game a loaded external package declares.
pub(crate) fn game_root_is_recognized(root: &Path) -> bool
{
    return super::discover_install_at(root).is_some()
        || !external_packages_for_root(root).is_empty();
}

/// The external-package install at `root`, when no compiled adapter claims it.
pub(crate) fn external_install_for_root(root: &Path) -> Option<ExternalInstall>
{
    for package in external_packages_for_root(root)
    {
        let Some(discovery) = package.discovery.as_ref() else
        {
            continue;
        };
        let Some((game_root, executable)) = discovery.matched_install(root) else
        {
            continue;
        };
        if super::discover_install_at(&game_root).is_some()
        {
            continue;
        }
        let variants = external_variants(&package, &executable);
        return Some(ExternalInstall {
            game: package.game.clone(),
            root: game_root,
            executable,
            variants,
        });
    }
    return None;
}

/// Package-defined content component rules for the game at `root`, when no
/// compiled adapter claims the root.
pub(crate) fn external_component_rules_for_root(
    root: &Path,
) -> Vec<crate::capabilities::package_store::PackageComponentRule>
{
    return external_packages_for_root(root)
        .iter()
        .find_map(|package| package.components.as_ref())
        .map(|components| components.rules.clone())
        .unwrap_or_default();
}

/// The bootstrap checks a loaded external package declares for the game at
/// `root`, when no compiled adapter claims the root.
pub(crate) fn external_bootstrap_spec_for_root(
    root: &Path,
) -> Option<crate::capabilities::package_store::BootstrapSpec>
{
    return external_packages_for_root(root)
        .iter()
        .find_map(|package| package.bootstrap.clone());
}

/// The doctor checks a loaded external package declares for the game at
/// `root`, when no compiled adapter claims the root.
pub(crate) fn external_diagnostics_spec_for_root(
    root: &Path,
) -> Option<crate::capabilities::package_store::DiagnosticsSpec>
{
    return external_packages_for_root(root)
        .iter()
        .find_map(|package| package.diagnostics.clone());
}

/// The load-order policy a loaded external package declares for the game at
/// `root`, when no compiled adapter claims the root.
pub(crate) fn external_load_order_spec_for_root(
    root: &Path,
) -> Option<crate::capabilities::package_store::LoadOrderSpec>
{
    return external_packages_for_root(root)
        .iter()
        .find_map(|package| package.load_order.clone());
}

/// The saves specification a loaded external package declares for the game at
/// `root`, when no compiled adapter claims the root.
pub(crate) fn external_save_spec_for_root(root: &Path) -> Option<crate::prelude::SaveSpec>
{
    return external_packages_for_root(root)
        .iter()
        .find_map(|package| package.saves.clone());
}

/// One launchable variant of an external-package game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ExternalVariant
{
    pub(crate) id: String,
    pub(crate) display_name: String,
    pub(crate) executables: Vec<String>,
    pub(crate) episodes: Vec<String>,
}

/// An install recognized from a loaded external package's discovery spec.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExternalInstall
{
    pub(crate) game: GameId,
    pub(crate) root: PathBuf,
    pub(crate) executable: String,
    pub(crate) variants: Vec<ExternalVariant>,
}

fn external_variants(package: &crate::capabilities::package_store::LoadedPackage, executable: &str) -> Vec<ExternalVariant>
{
    if let Some(spec) = &package.variants
    {
        return spec
            .variants
            .iter()
            .map(|variant| ExternalVariant {
                id: variant.id.clone(),
                display_name: variant.display_name.clone(),
                executables: variant.executables.clone(),
                episodes: variant.episodes.clone(),
            })
            .collect();
    }
    return vec![ExternalVariant {
        id: package.game.as_str().to_string(),
        display_name: package.game.as_str().to_string(),
        executables: vec![executable.to_string()],
        episodes: Vec::new(),
    }];
}

/// Discover external-package games under each root and one level below it,
/// mirroring the bounded search `discover_installs` uses. Compiled adapters
/// take precedence: a root a compiled adapter claims is not reported here.
pub(crate) fn discover_external_installs(
    roots: &[PathBuf],
    packages: &PackageSet,
) -> Vec<ExternalInstall>
{
    let mut found: Vec<ExternalInstall> = Vec::new();
    for root in roots
    {
        let mut candidates = vec![root.clone()];
        if let Ok(entries) = fs::read_dir(root)
        {
            for entry in entries.filter_map(|entry| entry.ok())
            {
                if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
                {
                    candidates.push(entry.path());
                }
            }
        }
        for candidate in candidates
        {
            if super::discover_install_at(&candidate).is_some()
            {
                continue;
            }
            for record in packages.records()
            {
                let PackageOutcome::Loaded(package) = &record.outcome else
                {
                    continue;
                };
                if package.adapter.is_some()
                {
                    continue;
                }
                let Some(discovery) = &package.discovery else
                {
                    continue;
                };
                let Some((game_root, executable)) = discovery.matched_install(&candidate) else
                {
                    continue;
                };
                if super::discover_install_at(&game_root).is_some()
                {
                    continue;
                }
                let variants = external_variants(package, &executable);
                let install = ExternalInstall {
                    game: package.game.clone(),
                    root: game_root,
                    executable,
                    variants,
                };
                if !found.contains(&install)
                {
                    found.push(install);
                }
            }
        }
    }
    found.sort_by(|left, right| left.game.cmp(&right.game).then(left.root.cmp(&right.root)));
    return found;
}
