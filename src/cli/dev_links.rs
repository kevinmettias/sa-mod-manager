//! `dev-link`, `dev-unlink` and `dev-status`: in-place working folders used as packages.

use crate::prelude::{AppError, collect_local_packages, DevLinkRequest, link_dev_folder, PathBuf, read_active_profile, refresh_local_package, safe_name, unlink_dev_package};
use super::{default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, print_json_report};

pub(super) const PATH_LIST_LIMIT: usize = 20;

pub(super) fn handle_dev_unlink_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut id: Option<String> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--profile" =>
            {
                profile = Some(safe_name(
                    &iter
                        .next()
                        .ok_or_else(|| usage_error("--profile needs a name"))?,
                ));
            }
            GAME_FLAG =>
            {
                game_root = PathBuf::from(
                    iter.next()
                        .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?,
                );
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if id.is_some()
                {
                    return Err(usage_error("dev-unlink takes one package id"));
                }
                id = Some(safe_name(other));
            }
        }
    }
    let id = id.ok_or_else(|| usage_error("dev-unlink needs a package id"))?;
    // Unlinking takes the run lock itself.
    let report = unlink_dev_package(&game_root, &id, profile.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "unlinked {}{}",
        report.id,
        if report.profiles.is_empty()
        {
            String::new()
        }
        else
        {
            format!(" from profile(s): {}", report.profiles.join(", "))
        }
    );
    if report.package_removed
    {
        println!("the local package record and mod config were moved to trash");
    }
    return Ok(());
}

pub(super) fn handle_dev_link_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut target: Option<String> = None;
    let mut id: Option<String> = None;
    let mut source_subpath: Option<String> = None;
    let mut source: Option<PathBuf> = None;
    let mut json = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--profile" => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error("--profile needs a name"))?;
                profile = Some(safe_name(&value));
            }
            "--target" => {
                target = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--target needs a game-relative path"))?,
                );
            }
            "--id" => {
                id = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--id needs a name"))?,
                );
            }
            "--source" => {
                source_subpath = Some(
                    iter.next()
                        .ok_or_else(|| usage_error("--source needs a relative path"))?,
                );
            }
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(AppError::CommandLine(format!("unexpected argument `{other}`")));
            }
            other => {
                if source.is_some()
                {
                    return Err(usage_error("dev-link takes one source folder"));
                }
                source = Some(PathBuf::from(other));
            }
        }
    }
    let Some(source) = source else {
        return Err(usage_error("dev-link needs a working folder"));
    };
    let Some(target) = target else {
        return Err(usage_error("dev-link needs --target <game-relative path>"));
    };
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    // Linking takes the run lock itself.
    let report = link_dev_folder(DevLinkRequest {
        game_root: &game_root,
        profile: &profile,
        source: &source,
        target: &target,
        id: id.as_deref(),
        source_subpath: source_subpath.as_deref(),
    })?;
    if json
    {
        let text = serde_json::to_string_pretty(&report)
            .map_err(|err| AppError::Tool(format!("serialize dev link: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!(
        "linked: {} ({} file(s)) from {} into profile {}",
        report.id,
        report.files,
        report.source,
        report.profile
    );
    println!("target: {}", report.target);
    println!("config : {}", report.config);
    println!("manifest: {}", report.manifest);
    return Ok(());
}

/// List the in-place packages (dev links and adopted live folders) with their
/// current file counts and profile state, so the edit → deploy loop can see
/// what is stale or missing.
pub(super) fn handle_dev_status_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut game_root = default_game_root_path();
    let mut profile: Option<String> = None;
    let mut json = false;
    let mut refresh = false;
    let mut iter = arguments.into_iter();
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--refresh" => refresh = true,
            GAME_FLAG => {
                let value = iter
                    .next()
                    .ok_or_else(|| usage_error(GAME_FLAG_REQUIRES_PATH))?;
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') => {
                return Err(usage_error(&format!("unexpected argument `{other}`")));
            }
            other => {
                if profile.is_some()
                {
                    return Err(usage_error("dev-status takes at most one profile name"));
                }
                profile = Some(safe_name(other));
            }
        }
    }
    let profile = profile.unwrap_or_else(|| read_active_profile(&game_root));
    let mut packages = collect_local_packages(&game_root, &profile)?;
    let mut refreshed = 0usize;
    if refresh
    {
        for package in &packages
        {
            refresh_local_package(&game_root, &package.id)?;
            refreshed = refreshed.saturating_add(1);
        }
        packages = collect_local_packages(&game_root, &profile)?;
    }
    if json
    {
        let text = serde_json::to_string_pretty(&packages)
            .map_err(|err| AppError::Tool(format!("serialize local packages: {err}")))?;
        println!("{text}");
        return Ok(());
    }
    println!("profile: {profile}");
    if refreshed > 0
    {
        println!("refreshed {refreshed} package baseline(s)");
    }
    if packages.is_empty()
    {
        println!("no local (in-place) packages");
        return Ok(());
    }
    println!("{} local package(s):", packages.len());
    for package in &packages
    {
        let target = package.target.as_deref().unwrap_or("(live folder)");
        let missing = if package.source_exists
        {
            String::new()
        }
        else
        {
            " [source missing]".to_string()
        };
        let state = if package.in_profile
        {
            if package.enabled
            {
                "enabled"
            }
            else
            {
                "disabled"
            }
        }
        else
        {
            "not in profile"
        };
        println!(
            "  {} [{}]{} {} -> {} ({} file(s){})",
            package.id,
            package.kind,
            missing,
            package.source,
            target,
            package.current_files,
            describe_changed_files(package.recorded_files, package.current_files)
        );
        println!("    profile: {state}");
        if let Some(drift) = &package.drift
        {
            if drift.changed.is_empty() && drift.added.is_empty() && drift.removed.is_empty()
            {
                println!("    files: unchanged since link");
            }
            else
            {
                println!(
                    "    files since link: {} changed, {} added, {} removed",
                    drift.changed.len(),
                    drift.added.len(),
                    drift.removed.len()
                );
                print_drift_paths("changed", &drift.changed);
                print_drift_paths("added", &drift.added);
                print_drift_paths("removed", &drift.removed);
            }
        }
    }
    return Ok(());
}

/// Print at most a readable number of drifted paths per category.
pub(super) fn print_drift_paths(label: &str, paths: &[String])
{
    for path in paths.iter().take(PATH_LIST_LIMIT)
    {
        println!("      {label}: {path}");
    }
    let more = paths.len().saturating_sub(PATH_LIST_LIMIT);
    if more > 0
    {
        println!("      {label}: … and {more} more");
    }
}

/// The `changed: N -> M` suffix for a linked package, or nothing when the
/// file counts agree.
pub(super) fn describe_changed_files(recorded_files: usize, current_files: usize) -> String
{
    if current_files == recorded_files
    {
        return String::new();
    }
    return format!(", changed: {recorded_files} -> {current_files} file(s)");
}
