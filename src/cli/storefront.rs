//! `storefront`: browse, search, resolve, fetch, acquire and install from a storefront.

use crate::prelude::{acquire_github_package, acquire_nexus_package, AppError, browse_package_source, fetch_github_asset, fetch_nexus_asset, GithubAcquire, install_storefront_package, NexusAcquire, PathBuf, read_active_profile, read_storefront_catalog, resolve_github_package, resolve_nexus_package, safe_name, save_external_catalog, search_github_packages, search_nexus_packages};
use super::{default_game_root_path, usage_error, GAME_FLAG, GAME_FLAG_REQUIRES_PATH, print_json_report};

mod acquire;
mod fetch;
mod resolve;
mod catalog;
mod search;
mod install;
mod nexus_flag;

pub(super) use self::acquire::handle_storefront_acquire_command;
pub(super) use self::fetch::handle_storefront_fetch_command;
pub(super) use self::resolve::handle_storefront_resolve_command;
pub(super) use self::catalog::handle_storefront_catalog_command;
pub(super) use self::search::handle_storefront_search_command;
pub(super) use self::install::handle_storefront_install_command;
pub(super) use self::nexus_flag::parse_nexus_flag;

pub(super) fn handle_storefront_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let mut iter = arguments.into_iter();
    let subcommand = iter
        .next()
        .ok_or_else(|| usage_error("storefront needs a subcommand; try `storefront browse <dir>`"))?;
    if subcommand == "install"
    {
        return handle_storefront_install_command(iter.collect());
    }
    if subcommand == "search"
    {
        return handle_storefront_search_command(iter.collect());
    }
    if subcommand == "resolve"
    {
        return handle_storefront_resolve_command(iter.collect());
    }
    if subcommand == "fetch"
    {
        return handle_storefront_fetch_command(iter.collect());
    }
    if subcommand == "acquire"
    {
        return handle_storefront_acquire_command(iter.collect());
    }
    if subcommand == "catalog"
    {
        return handle_storefront_catalog_command(iter.collect());
    }
    if subcommand != "browse"
    {
        return Err(usage_error(&format!(
            "unknown storefront subcommand `{subcommand}`; expected browse"
        )));
    }
    let mut game_root = default_game_root_path();
    let mut source: Option<PathBuf> = None;
    let mut query: Option<String> = None;
    let mut json = false;
    while let Some(argument) = iter.next()
    {
        match argument.as_str()
        {
            "--json" => json = true,
            "--query" => {
                let Some(value) = iter.next() else {
                    return Err(usage_error("--query requires text"));
                };
                query = Some(value);
            }
            GAME_FLAG => {
                let Some(value) = iter.next() else {
                    return Err(usage_error(GAME_FLAG_REQUIRES_PATH));
                };
                game_root = PathBuf::from(value);
            }
            other if other.starts_with('-') =>
            {
                return Err(AppError::CommandLine(format!(
                    "unexpected argument `{other}`"
                )));
            }
            other =>
            {
                if source.is_some()
                {
                    return Err(usage_error(
                        "storefront browse takes one source directory",
                    ));
                }
                source = Some(PathBuf::from(other));
            }
        }
    }
    let source = source.ok_or_else(|| {
        usage_error("storefront browse needs a source directory")
    })?;
    let report = browse_package_source(&game_root, &source, query.as_deref())?;
    if json
    {
        print_json_report(&report)?;
        return Ok(());
    }
    println!(
        "source: {} — {} package(s), {} installable, {} refused",
        report.source,
        report.entries.len(),
        report.installable,
        report.refused
    );
    for entry in &report.entries
    {
        println!(
            "  {:<12} {:<24} {}{}{}",
            entry.status,
            entry.package_id.as_deref().unwrap_or("-"),
            entry
                .display_name
                .as_deref()
                .map(|name| format!("{name} "))
                .unwrap_or_default(),
            entry.path,
            if entry.already_imported {
                " [imported]"
            } else {
                ""
            }
        );
        if let Some(version) = &entry.version
        {
            println!("    version: {version}");
        }
        for dependency in &entry.dependencies
        {
            println!("    dependency: {dependency}");
        }
        if let Some(error) = &entry.error
        {
            println!("    {error}");
        }
        for warning in &entry.warnings
        {
            println!("    warning: {warning}");
        }
    }
    return Ok(());
}
