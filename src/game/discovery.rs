//! Finding game installs on disk from loaded package discovery and variant
//! definitions, plus the game root a user-supplied path resolves to.

use super::{log_warn, Path, GameInstall, GameAdapterId, GameVariant, StrategySelection, fs, PathBuf, safe_name};
use crate::capabilities::package_store::{LoadedPackage, PackageSet};

/// Inspect one directory as a game root (or a Steam wrapper containing a nested
/// game root). Returns `None` when no loaded package declares a matching
/// executable and variant.
pub(crate) fn discover_install_at(root: &Path) -> Option<GameInstall>
{
    return matching_installs(root).into_iter().next();
}

/// Every loaded package whose discovery markers are present at `root`, in
/// package-id order. One root normally matches at most one; more than one is
/// an ambiguous resolution, not a silent first-wins choice.
pub(crate) fn matching_installs(root: &Path) -> Vec<GameInstall>
{
    let Some(packages) = platform_packages() else
    {
        return Vec::new();
    };
    return matching_installs_with_packages(root, packages.as_ref());
}

type PackageSignature = Vec<(PathBuf, Option<std::time::SystemTime>)>;

/// Load the platform package registry, reusing the parsed set while the
/// package directories and manifests are unchanged. Discovery runs often in
/// one command or UI frame; re-parsing and hashing every package each time is
/// needlessly expensive.
fn platform_packages() -> Option<std::sync::Arc<PackageSet>>
{
    static CACHE: std::sync::OnceLock<
        std::sync::Mutex<Option<(PackageSignature, std::sync::Arc<PackageSet>)>>,
    > = std::sync::OnceLock::new();
    let roots = crate::capabilities::platform_package_roots().ok()?;
    let signature = package_roots_signature(&roots);
    let cache = CACHE.get_or_init(|| std::sync::Mutex::new(None));
    let mut guard = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((known, packages)) = guard.as_ref()
        && *known == signature
    {
        return Some(packages.clone());
    }
    let packages = std::sync::Arc::new(crate::capabilities::load_packages(&roots).ok()?);
    *guard = Some((signature, packages.clone()));
    return Some(packages);
}

fn package_roots_signature(
    roots: &crate::capabilities::package_store::PackageRoots,
) -> PackageSignature
{
    let mut signature = Vec::new();
    for root in roots
        .configured
        .iter()
        .chain([&roots.installed, &roots.bundled])
    {
        let modified = fs::metadata(root).and_then(|metadata| metadata.modified()).ok();
        signature.push((root.clone(), modified));
    }
    return signature;
}

/// Package-driven install matches for a caller-supplied package registry.
pub(crate) fn matching_installs_with_packages(
    root: &Path,
    packages: &PackageSet,
) -> Vec<GameInstall>
{
    let mut installs = Vec::new();
    if !root.is_dir()
    {
        return installs;
    }
    for record in packages.records()
    {
        let crate::capabilities::package_store::PackageOutcome::Loaded(package) = &record.outcome
        else
        {
            continue;
        };
        let Some(adapter) = package.adapter else
        {
            continue;
        };
        let Some(discovery) = package.discovery.as_ref() else
        {
            continue;
        };
        let Some((game_root, executable)) = discovery.matched_install(root) else
        {
            continue;
        };
        let Some(resolved) = packages.resolved(&record.id) else
        {
            continue;
        };
        if let Some(install) =
            install_from_package(&resolved, adapter, &game_root, &executable, root)
        {
            installs.push(install);
        }
    }
    return installs;
}

fn install_from_package(
    package: &LoadedPackage,
    adapter: GameAdapterId,
    game_root: &Path,
    matched_executable: &str,
    wrapper_root: &Path,
) -> Option<GameInstall>
{
    let spec = package.variants.as_ref()?;
    let strategies = StrategySelection::for_package(package);
    let mut variants = Vec::new();
    for variant in &spec.variants
    {
        if let Some(required) = &variant.requires_file
            && !game_root.join(required).is_file()
        {
            continue;
        }
        if let Some(marker) = &variant.marker_file
        {
            let content = fs::read_to_string(game_root.join(marker))
                .unwrap_or_default()
                .to_ascii_lowercase();
            if let Some(contains) = &variant.marker_contains
                && !content.contains(&contains.to_ascii_lowercase())
            {
                continue;
            }
            if let Some(lacks) = &variant.marker_lacks
                && content.contains(&lacks.to_ascii_lowercase())
            {
                continue;
            }
        }
        let mut executables: Vec<String> = variant
            .executables
            .iter()
            .filter(|executable| game_root.join(executable).is_file())
            .cloned()
            .collect();
        if executables.is_empty()
        {
            continue;
        }
        for executable in &variant.optional_executables
        {
            if game_root.join(executable).is_file() && !executables.contains(executable)
            {
                executables.push(executable.clone());
            }
        }
        let mut episodes = variant.episodes.clone();
        for marker in &variant.episode_markers
        {
            if game_root.join(&marker.folder).is_dir() && !episodes.contains(&marker.label)
            {
                episodes.push(marker.label.clone());
            }
        }
        variants.push(GameVariant {
            id: variant.id.clone(),
            display_name: variant.display_name.clone(),
            evidence: vec![format!(
                "executable: {}",
                game_root.join(&executables[0]).display()
            )],
            executables,
            episodes,
            strategies: strategies.clone(),
        });
    }
    if variants.is_empty()
    {
        return None;
    }
    let display_name = package
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.name.clone())
        .unwrap_or_else(|| adapter.display_name().to_string());
    let mut evidence = vec![format!(
        "executable: {}",
        game_root.join(matched_executable).display()
    )];
    if game_root != wrapper_root
    {
        evidence.push(format!("nested game root under {}", wrapper_root.display()));
    }
    return Some(GameInstall {
        id: install_id(adapter, game_root),
        adapter,
        display_name,
        root: game_root.display().to_string(),
        variants,
        evidence,
    });
}

/// The game root of the install at `path`: the folder discovery reports, which
/// differs from `path` when the game sits below a wrapper (GTA IV Complete
/// Edition under Steam's `Grand Theft Auto IV/GTAIV`). A path that is not a
/// supported install is returned unchanged. Every user-supplied game root
/// (`--install`, `--game`, config, environment, detection) goes through this,
/// so placement, state and launch all use the folder the game actually runs
/// from.
pub(crate) fn install_root_for(path: &Path) -> PathBuf
{
    // Journals, run records and printed commands name game files by the game
    // root: a relative one (`--game .`) read from another working folder named
    // other files, so a run prepared with it could not be cleaned up elsewhere.
    let path = crate::reporting::absolute_path(without_stray_quote(path));
    if let Some(install) = discover_install_at(&path)
    {
        return PathBuf::from(install.root);
    }
    if let Some(external) = crate::game::GameContext::resolve(&path).external_install()
    {
        return external.root;
    }
    return path;
}

/// A folder typed on the Windows command line as `"F:\Games\GTA SA\"` arrives as
/// `F:\Games\GTA SA"`: the backslash before the closing quote escapes it, and
/// the still-open quote takes every later argument into the same one. No
/// Windows path holds a `"`, so the folder is the text before it; what was
/// swallowed after it is lost, and said so.
pub(super) fn without_stray_quote(path: &Path) -> PathBuf
{
    let Some(text) = path.to_str() else
    {
        return path.to_path_buf();
    };
    let Some((folder, rest)) = text.split_once('"') else
    {
        return path.to_path_buf();
    };
    let rest = rest.trim_matches(|character: char| character.is_whitespace() || character == '"');
    if !rest.is_empty()
    {
        log_warn!(
            "the folder `{folder}` ended in a backslash before its closing quote, which escapes it; \
             `{rest}` was read as part of it and ignored: drop the trailing backslash"
        );
    }
    return PathBuf::from(folder.trim_end());
}

/// Discover installs directly under each root and one level below it. This is
/// deliberately bounded: Steam's `common` folder is the intended root, and we
/// never walk an entire drive.
pub(crate) fn discover_installs(roots: &[PathBuf]) -> Vec<GameInstall>
{
    let packages = platform_packages()
        .unwrap_or_else(|| std::sync::Arc::new(PackageSet::default()));
    let mut installs = Vec::new();
    for root in roots
    {
        if let Some(install) =
            matching_installs_with_packages(root, packages.as_ref()).into_iter().next()
        {
            installs.push(install);
        }
        let Ok(entries) = fs::read_dir(root) else
        {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok())
        {
            if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
            {
                continue;
            }
            if let Some(install) = matching_installs_with_packages(&entry.path(), packages.as_ref())
                .into_iter()
                .next()
            {
                installs.push(install);
            }
        }
    }
    installs.sort_by(|left, right| left.id.cmp(&right.id));
    installs.dedup_by(|left, right| left.id == right.id);
    return installs;
}

pub(super) fn install_id(adapter: GameAdapterId, root: &Path) -> String
{
    return safe_name(&format!("{}-{}", adapter.as_str(), root.display()));
}
