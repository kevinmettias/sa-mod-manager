//! `packages`: load and list the adapter packages from the installed and bundled
//! roots, and hand its subcommands to `package_library`.

use crate::capabilities::{
    PackageOutcome, PackageRecord, PackageSourceKind, PackageRoots, load_packages,
    platform_package_roots,
};
use crate::prelude::AppError;
use super::{package_library, print_json_report, usage_error};

pub(super) fn handle_packages_command(mut arguments: Vec<String>) -> Result<(), AppError>
{
    let subcommand = match arguments.first().map(String::as_str)
    {
        Some("validate") => Some(package_library::handle_validate_command as fn(Vec<String>) -> Result<(), AppError>),
        Some("install") => Some(package_library::handle_install_command as fn(Vec<String>) -> Result<(), AppError>),
        Some("remove") => Some(package_library::handle_remove_command as fn(Vec<String>) -> Result<(), AppError>),
        _ => None,
    };
    if let Some(handle) = subcommand
    {
        arguments.remove(0);
        return handle(arguments);
    }
    let mut json = false;
    for argument in arguments
    {
        if argument == "--json"
        {
            json = true;
            continue;
        }
        return Err(usage_error(&format!("unexpected argument `{argument}`")));
    }
    let roots = platform_package_roots()?;
    let packages = load_packages(&roots)?;
    if json
    {
        let listing: Vec<serde_json::Value> = packages
            .records()
            .iter()
            .map(package_entry)
            .collect();
        print_json_report(&listing)?;
        return Ok(());
    }
    if packages.records().is_empty()
    {
        print_no_packages(&roots);
        return Ok(());
    }
    for record in packages.records()
    {
        print_package_record(record);
    }
    return Ok(());
}

fn package_entry(record: &PackageRecord) -> serde_json::Value
{
    let source = source_label(record);
    return match &record.outcome
    {
        PackageOutcome::Loaded(package) => serde_json::json!({
            "id": record.id,
            "status": "loaded",
            "source": source,
            "source_root": record.source_root.display().to_string(),
            "directory": record.directory.display().to_string(),
            "version": package.version,
            "contract": package.contract,
            "game": package.game,
            "adapter": package.is_game_package().then(|| package.game.as_str()),
            "shared": !package.is_game_package(),
            "depends": package.depends,
            "capabilities": package.capabilities,
            "content_identity": package.content_identity,
            "shadows": record.shadows,
        }),
        PackageOutcome::Rejected { reason } => serde_json::json!({
            "id": record.id,
            "status": "rejected",
            "source": source,
            "source_root": record.source_root.display().to_string(),
            "directory": record.directory.display().to_string(),
            "reason": reason,
            "shadows": record.shadows,
        }),
        PackageOutcome::Skew {
            package_contract,
            host_contract,
        } => serde_json::json!({
            "id": record.id,
            "status": "skew",
            "source": source,
            "source_root": record.source_root.display().to_string(),
            "directory": record.directory.display().to_string(),
            "package_contract": package_contract,
            "host_contract": host_contract,
            "shadows": record.shadows,
        }),
    };
}

fn print_package_record(record: &PackageRecord)
{
    let source = source_label(record);
    match &record.outcome
    {
        PackageOutcome::Loaded(package) =>
        {
            let capabilities = if package.capabilities.is_empty()
            {
                "-".to_string()
            }
            else
            {
                package
                    .capabilities
                    .iter()
                    .map(|capability| capability.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            println!(
                "{} {} contract {} capabilities {} [{}] {}{}",
                record.id,
                package.version,
                package.contract,
                capabilities,
                source,
                record.source_root.display(),
                shadow_suffix(record)
            );
        }
        PackageOutcome::Rejected { reason } =>
        {
            println!(
                "{} rejected: {} [{}] {}",
                record.id,
                reason,
                source,
                record.source_root.display()
            );
            print_shadows(record);
        }
        PackageOutcome::Skew {
            package_contract,
            host_contract,
        } =>
        {
            println!(
                "{} skew: package contract {} is newer than host contract {} [{}] {}",
                record.id,
                package_contract,
                host_contract,
                source,
                record.source_root.display()
            );
            print_shadows(record);
        }
    }
}

fn source_label(record: &PackageRecord) -> &'static str
{
    return match record.source
    {
        PackageSourceKind::Configured => "configured",
        PackageSourceKind::Installed => "installed",
        PackageSourceKind::Bundled => "bundled",
    };
}

fn shadow_suffix(record: &PackageRecord) -> String
{
    if record.shadows.is_empty()
    {
        return String::new();
    }
    let shadows: Vec<String> = record
        .shadows
        .iter()
        .map(|shadow| {
            format!(
                "{} at {}",
                source_kind_label(shadow.source),
                shadow.source_root.display()
            )
        })
        .collect();
    return format!(" shadows {}", shadows.join(", "));
}

fn print_shadows(record: &PackageRecord)
{
    for shadow in &record.shadows
    {
        println!(
            "  shadows {} at {}",
            source_kind_label(shadow.source),
            shadow.source_root.display()
        );
    }
}

fn source_kind_label(source: PackageSourceKind) -> &'static str
{
    return match source
    {
        PackageSourceKind::Configured => "configured",
        PackageSourceKind::Installed => "installed",
        PackageSourceKind::Bundled => "bundled",
    };
}

fn print_no_packages(roots: &PackageRoots)
{
    println!("no adapter packages loaded");
    if roots.configured.is_empty()
    {
        println!("configured roots: none (set `package_roots` in config.json or SA_MOD_MANAGER_PACKAGE_ROOTS)");
    }
    else
    {
        for root in &roots.configured
        {
            println!("configured root: {}", root.display());
        }
    }
    println!("installed root: {}", roots.installed.display());
    println!("bundled root: {}", roots.bundled.display());
    println!("add one with `packages install <folder or zip>`, or set `package_roots` to a folder of packages");
}
