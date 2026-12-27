//! Finding game installs on disk from what the loaded packages say about their
//! folders and variants.

use std::collections::BTreeSet;

use super::model::{GameInstall, GameVariant, StrategySelection};
use crate::capabilities::package_store::{LoadedPackage, PackageSet, platform_packages};
use crate::prelude::{AppError, GameId, Path, PathBuf, fs, log_warn, safe_name};

/// Inspect one directory as a game root (or a Steam wrapper containing a nested
/// game root). Returns `None` when no loaded package declares a matching
/// executable and variant, or when more than one package claims the root.
pub(crate) fn discover_install_at(root: &Path) -> Option<GameInstall>
{
    return only_install(root, &platform_packages()?);
}

/// The install at `root` when exactly one loaded package claims it.
// multi-match-resolution: single-install discovery
fn only_install(root: &Path, packages: &PackageSet) -> Option<GameInstall>
{
    let mut matched = matching_installs(root, packages);
    if matched.len() > 1
    {
        return None;
    }
    return matched.pop().map(|(_, install)| install);
}

/// Every loaded package that claims `root`, with the install it finds there, in
/// package-id order. One root normally matches at most one; more than one is
/// an ambiguous resolution, not a silent first-wins choice. A package that
/// builds on the package of a game recognises the same folder; it speaks for
/// both, so the other one is not in the list.
pub(crate) fn matching_installs(
    root: &Path,
    packages: &PackageSet,
) -> Vec<(LoadedPackage, GameInstall)>
{
    let mut matched: Vec<(&str, LoadedPackage, GameInstall)> = Vec::new();
    if !root.is_dir()
    {
        return Vec::new();
    }
    for record in packages.records()
    {
        if !matches!(record.outcome, crate::capabilities::package_store::PackageOutcome::Loaded(_))
        {
            continue;
        }
        let Some(package) = packages.resolved(&record.id) else
        {
            continue;
        };
        let Some((game_root, executable)) = package_matched_install(&package, root) else
        {
            continue;
        };
        if let Some(install) = install_from_package(&package, &game_root, &executable, root)
        {
            matched.push((record.id.as_str(), package, install));
        }
    }
    let extended: BTreeSet<&str> = matched
        .iter()
        .map(|(id, _, _)| return *id)
        .filter(|id| {
            return matched.iter().any(|(extension, _, _)| return packages.builds_on(extension, id));
        })
        .collect();
    return matched
        .into_iter()
        .filter(|(id, _, _)| return !extended.contains(id))
        .map(|(_, package, install)| return (package, install))
        .collect();
}

/// The game root and executable a loaded package claims for `root`: a
/// package-contributed `discover_install` plugin runs first (it can recognise
/// layouts the declarative discovery spec cannot express), then the package's
/// `discovery.toml` markers.
pub(crate) fn package_matched_install(
    package: &LoadedPackage,
    root: &Path,
) -> Option<(PathBuf, String)>
{
    if let Some(plugins) = package.plugins.as_ref()
    {
        for plugin in &plugins.plugins
        {
            if !plugin.declares_operation(crate::capabilities::PluginOperation::DiscoverInstall)
            {
                continue;
            }
            match discover_install_with_plugin(plugin, root)
            {
                Ok(Some(matched)) => return Some(matched),
                Ok(None) =>
                {}
                Err(err) =>
                {
                    log_warn!("discovery plugin `{}`: {err}", plugin.id);
                }
            }
        }
    }
    return package
        .discovery
        .as_ref()
        .and_then(|discovery| discovery.matched_install(root));
}

/// Invoke one package discovery plugin against `root` and validate the root
/// and executable it names.
pub(crate) fn discover_install_with_plugin(
    plugin: &crate::capabilities::package_store::ExternalPluginSpec,
    root: &Path,
) -> Result<Option<(PathBuf, String)>, AppError>
{
    let invalid = |reason: String| {
        return AppError::Usage(format!(
            "plugin `{}` discovery: {reason}",
            plugin.id
        ));
    };
    let response = crate::adapter_codecs::CodecSet::invoke_plugin(
        plugin,
        root,
        crate::capabilities::PluginOperation::DiscoverInstall.id(),
        &serde_json::json!({ "root": "." }),
    )?;
    let Some(matched) = response.get("matched").and_then(serde_json::Value::as_bool) else
    {
        return Err(invalid("response must have a boolean `matched`".to_string()));
    };
    if !matched
    {
        return Ok(None);
    }
    let Some(executable_text) = response.get("executable").and_then(serde_json::Value::as_str) else
    {
        return Err(invalid("a match must name a string `executable`".to_string()));
    };
    let executable_relative = crate::parsing::path_from_package_root(executable_text)
        .map_err(|reason| return invalid(format!("executable `{executable_text}`: {reason}")))?;
    if executable_relative.as_os_str().is_empty()
    {
        return Err(invalid("executable must name a file under the game root".to_string()));
    }
    let game_root_relative = match response.get("game_root")
    {
        None | Some(serde_json::Value::Null) => PathBuf::new(),
        Some(serde_json::Value::String(text)) =>
        {
            if text.trim().is_empty() || text.trim() == "."
            {
                PathBuf::new()
            }
            else
            {
                crate::parsing::path_from_package_root(text).map_err(|reason| {
                    return invalid(format!("game_root `{text}`: {reason}"));
                })?
            }
        }
        Some(_) => return Err(invalid("`game_root` must be a string or null".to_string())),
    };
    let game_root = if game_root_relative.as_os_str().is_empty()
    {
        root.to_path_buf()
    }
    else
    {
        root.join(&game_root_relative)
    };
    let root_canonical = fs::canonicalize(root)
        .map_err(|reason| return invalid(format!("root: {reason}")))?;
    let game_root_canonical = fs::canonicalize(&game_root)
        .map_err(|reason| return invalid(format!("game_root: {reason}")))?;
    if !game_root_canonical.starts_with(&root_canonical)
    {
        return Err(invalid("game_root escapes the discovered root".to_string()));
    }
    if !game_root_canonical.is_dir()
    {
        return Err(invalid("game_root is not a directory".to_string()));
    }
    let executable_path = game_root.join(&executable_relative);
    let executable_canonical = fs::canonicalize(&executable_path)
        .map_err(|reason| return invalid(format!("executable `{executable_text}`: {reason}")))?;
    if !executable_canonical.starts_with(&game_root_canonical)
    {
        return Err(invalid("executable escapes the game root".to_string()));
    }
    if !executable_canonical.is_file()
    {
        return Err(invalid(format!(
            "executable `{executable_text}` is not a file under the game root"
        )));
    }
    return Ok(Some((
        game_root,
        executable_relative.to_string_lossy().replace('\\', "/"),
    )));
}

/// The install a package finds at `game_root`, with the launchable variants
/// whose files are there. `None` when it declares variants and none is present.
fn install_from_package(
    package: &LoadedPackage,
    game_root: &Path,
    matched_executable: &str,
    wrapper_root: &Path,
) -> Option<GameInstall>
{
    let strategies = StrategySelection::for_package(package);
    let display_name = package
        .metadata
        .as_ref()
        .and_then(|metadata| metadata.name.clone())
        .unwrap_or_else(|| package.game.as_str().to_string());
    let matched_evidence = format!("executable: {}", game_root.join(matched_executable).display());
    let mut variants = Vec::new();
    // A package that tells no variants apart has one: the game itself.
    if package.variants.is_none()
    {
        variants.push(GameVariant {
            id: package.game.as_str().to_string(),
            display_name: display_name.clone(),
            executables: vec![matched_executable.to_string()],
            episodes: Vec::new(),
            strategies: strategies.clone(),
            evidence: vec![matched_evidence.clone()],
        });
    }
    for variant in package.variants.iter().flat_map(|spec| &spec.variants)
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
        let Some(evidence) = executables
            .first()
            .map(|executable| return format!("executable: {}", game_root.join(executable).display()))
        else
        {
            continue;
        };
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
            evidence: vec![evidence],
            executables,
            episodes,
            strategies: strategies.clone(),
        });
    }
    if variants.is_empty()
    {
        return None;
    }
    let mut evidence = vec![matched_evidence];
    if game_root != wrapper_root
    {
        evidence.push(format!("nested game root under {}", wrapper_root.display()));
    }
    return Some(GameInstall {
        id: install_id(&package.game, game_root),
        adapter: package.game.clone(),
        display_name,
        root: game_root.display().to_string(),
        executable: matched_executable.to_string(),
        variants,
        evidence,
    });
}

/// Discover installs directly under each root and one level below it. This is
/// deliberately bounded: Steam's `common` folder is the intended root, and we
/// never walk an entire drive.
pub(crate) fn discover_installs(roots: &[PathBuf]) -> Vec<GameInstall>
{
    return discover_installs_with_packages(roots, &platform_packages().unwrap_or_default());
}

/// Discover installs under each root using a caller-supplied package registry.
/// Ambiguous roots are omitted rather than assigned to the first package.
// multi-match-resolution: bounded install discovery
pub(crate) fn discover_installs_with_packages(
    roots: &[PathBuf],
    packages: &PackageSet,
) -> Vec<GameInstall>
{
    let mut installs = Vec::new();
    for root in roots
    {
        installs.extend(only_install(root, packages));
        let Ok(entries) = fs::read_dir(root) else
        {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok())
        {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
            {
                installs.extend(only_install(&entry.path(), packages));
            }
        }
    }
    installs.sort_by(|left, right| left.id.cmp(&right.id));
    installs.dedup_by(|left, right| left.id == right.id);
    return installs;
}

fn install_id(game: &GameId, root: &Path) -> String
{
    return safe_name(&format!("{}-{}", game.as_str(), root.display()));
}

/// Why a folder that several games claim is refused.
pub(crate) fn ambiguous_root_error(root: &Path, games: &[GameId]) -> AppError
{
    let names: Vec<&str> = games.iter().map(GameId::as_str).collect();
    return AppError::Usage(format!(
        "game folder {} matches more than one game ({}); it is ambiguous, so select a folder belonging to one game",
        root.display(),
        names.join(", ")
    ));
}

/// The games whose packages claim a folder, each once, in package order.
pub(crate) fn claiming_games(matched: &[(LoadedPackage, GameInstall)]) -> Vec<GameId>
{
    let mut games: Vec<GameId> = Vec::new();
    for (package, _) in matched
    {
        if !games.contains(&package.game)
        {
            games.push(package.game.clone());
        }
    }
    return games;
}

#[cfg(test)]
mod plugin_tests
{
    use super::*;
    use crate::test_support::{remove_fixture_tree, stub_plugin, test_fixture_root};

    #[test]
    fn a_discovery_plugin_can_recognise_a_nested_install_root()
    {
        let root = test_fixture_root("discovery-plugin");
        fs::create_dir_all(root.join("nested")).expect("create nested root");
        fs::write(root.join("nested/Game.exe"), b"exe").expect("write executable");
        let plugin = stub_plugin(
            &root.join("plugin"),
            "seventh.discovery",
            &["discover_install"],
            r#"{"matched":true,"game_root":"nested","executable":"Game.exe"}"#,
        );
        let matched = discover_install_with_plugin(&plugin, &root)
            .expect("discovery plugin matches")
            .expect("nested install");
        assert_eq!(matched.0, root.join("nested"));
        assert_eq!(matched.1, "Game.exe");

        let abstain = stub_plugin(
            &root.join("abstain"),
            "seventh.abstain",
            &["discover_install"],
            r#"{"matched":false}"#,
        );
        assert!(
            discover_install_with_plugin(&abstain, &root)
                .expect("abstaining plugin is valid")
                .is_none()
        );

        let escaping = stub_plugin(
            &root.join("escaping"),
            "seventh.escaping",
            &["discover_install"],
            r#"{"matched":true,"game_root":"../outside","executable":"Game.exe"}"#,
        );
        let error = discover_install_with_plugin(&escaping, &root)
            .expect_err("escaping discovery game root is refused");
        assert!(error.to_string().contains("unsafe"), "{error}");
        let missing = stub_plugin(
            &root.join("missing"),
            "seventh.missing",
            &["discover_install"],
            r#"{"matched":true,"executable":"Missing.exe"}"#,
        );
        let error = discover_install_with_plugin(&missing, &root)
            .expect_err("missing executable is refused");
        assert!(error.to_string().contains("executable"), "{error}");
        remove_fixture_tree(&root);
    }
}
