//! `packages`: load and list the adapter packages from the installed and bundled roots.

use crate::capabilities::{
    PackageOutcome, PackageRecord, PackageSourceKind, load_packages, platform_package_roots,
};
use crate::prelude::AppError;
use super::{print_json_report, usage_error};

pub(super) fn handle_packages_command(arguments: Vec<String>) -> Result<(), AppError>
{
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
            "adapter": package.adapter,
            "capabilities": package.capabilities,
            "content_identity": package.content_identity,
        }),
        PackageOutcome::Rejected { reason } => serde_json::json!({
            "id": record.id,
            "status": "rejected",
            "source": source,
            "source_root": record.source_root.display().to_string(),
            "directory": record.directory.display().to_string(),
            "reason": reason,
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
                package.capabilities.join(", ")
            };
            println!(
                "{} {} contract {} capabilities {} [{}] {}",
                record.id,
                package.version,
                package.contract,
                capabilities,
                source,
                record.source_root.display()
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
        }
    }
}

fn source_label(record: &PackageRecord) -> &'static str
{
    return match record.source
    {
        PackageSourceKind::Installed => "installed",
        PackageSourceKind::Bundled => "bundled",
    };
}
