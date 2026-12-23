//! Finding game installs on disk from loaded package discovery and variant
//! definitions, plus the game root a user-supplied path resolves to.

use super::{log_warn, Path, GameInstall, GameId, GameVariant, StrategySelection, fs, PathBuf, safe_name};
use crate::capabilities::package_store::{LoadedPackage, PackageSet};

/// Inspect one directory as a game root (or a Steam wrapper containing a nested
/// game root). Returns `None` when no loaded package declares a matching
/// executable and variant, or when more than one package claims the root.
// multi-match-resolution: single-install discovery
pub(crate) fn discover_install_at(root: &Path) -> Option<GameInstall>
{
    let mut installs = matching_installs(root);
    if installs.len() == 1
    {
        return installs.pop();
    }
    return None;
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
pub(super) fn platform_packages() -> Option<std::sync::Arc<PackageSet>>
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
        if !package.is_compiled_adapter()
        {
            continue;
        }
        let Some(resolved) = packages.resolved(&record.id) else
        {
            continue;
        };
        let Some((game_root, executable)) = package_matched_install(&resolved, root) else
        {
            continue;
        };
        if let Some(install) =
            install_from_package(&resolved, &game_root, &executable, root)
        {
            installs.push(install);
        }
    }
    return installs;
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
) -> Result<Option<(PathBuf, String)>, crate::prelude::AppError>
{
    let invalid = |reason: String| {
        return crate::prelude::AppError::Usage(format!(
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

pub(super) fn install_from_package(
    package: &LoadedPackage,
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
        .unwrap_or_else(|| package.game.as_str().to_string());
    let mut evidence = vec![format!(
        "executable: {}",
        game_root.join(matched_executable).display()
    )];
    if game_root != wrapper_root
    {
        evidence.push(format!("nested game root under {}", wrapper_root.display()));
    }
    return Some(GameInstall {
        id: install_id(&package.game, game_root),
        adapter: package.game.clone(),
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
    let context = crate::game::GameContext::resolve(&path);
    if let Some(install) = context.install.as_ref()
    {
        return PathBuf::from(&install.root);
    }
    if let Some(external) = context.external_install()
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
    return discover_installs_with_packages(roots, packages.as_ref());
}

/// Discover installs under each root using a caller-supplied package registry.
/// Ambiguous roots are omitted rather than assigned to the first package.
// multi-match-resolution: bounded install discovery
pub(super) fn discover_installs_with_packages(
    roots: &[PathBuf],
    packages: &PackageSet,
) -> Vec<GameInstall>
{
    let mut installs = Vec::new();
    for root in roots
    {
        if !matches!(
            super::resolution::resolve_game_at(root, packages),
            super::GameResolution::Ambiguous(_)
        )
        {
            let mut matched = matching_installs_with_packages(root, packages);
            if matched.len() == 1
                && let Some(install) = matched.pop()
            {
                installs.push(install);
            }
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
            if matches!(
                super::resolution::resolve_game_at(&entry.path(), packages),
                super::GameResolution::Ambiguous(_)
            )
            {
                continue;
            }
            let mut matched =
                matching_installs_with_packages(&entry.path(), packages);
            if matched.len() == 1
                && let Some(install) = matched.pop()
            {
                installs.push(install);
            }
        }
    }
    installs.sort_by(|left, right| left.id.cmp(&right.id));
    installs.dedup_by(|left, right| left.id == right.id);
    return installs;
}

pub(super) fn install_id(game: &GameId, root: &Path) -> String
{
    return safe_name(&format!("{}-{}", game.as_str(), root.display()));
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
