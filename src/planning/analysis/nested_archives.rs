//! Deep inspection of archives nested inside a package, bounded by depth and the shared extraction budget.

use crate::prelude::{
    AppError, ExtractBudget, NestedArchiveInfo, PackageEntry, PackageReport, Path, classify_package_shape,
    extract_archive_entry_to_file, fs, is_nested_archive_entry, log_warn, state_directory,
};
use crate::model::PackageShapeRule;
use super::list_archive_entries;

/// Depth cap for deep inspection; matches the extractor's nested-archive cap.
pub(super) const DEEP_INSPECT_MAX_DEPTH: usize = 3;

/// A nested package being inspected and the extraction context it runs in.
pub(super) struct NestedPackage<'a>
{
    pub(super) package: &'a Path,
    pub(super) entries: &'a [PackageEntry],
    pub(super) depth: usize,
}

pub(super) struct Extraction<'a>
{
    pub(super) work: &'a Path,
    pub(super) budget: &'a ExtractBudget,
    pub(super) shape_rules: &'a [PackageShapeRule],
}

pub(super) fn collect_nested_archive_inspections(
    report: &mut PackageReport,
    shape_rules: &[PackageShapeRule],
) -> Result<(), AppError>
{
    let work = state_directory(&report.game_root)
        .join("tmp")
        .join(format!("deep-{}", std::process::id()));
    if work.exists()
    {
        fs::remove_dir_all(&work)?;
    }
    fs::create_dir_all(&work)?;
    let budget = ExtractBudget::new();
    let package = report.package.clone();
    let mut nested = Vec::new();
    let outcome = inspect_nested_entries(
        NestedPackage { package: &package, entries: &report.entries, depth: 1 },
        Extraction { work: &work, budget: &budget, shape_rules },
        &mut nested,
    );
    // The temp tree is scratch: remove it whether or not inspection succeeded.
    if let Err(err) = fs::remove_dir_all(&work)
    {
        log_warn!("could not remove deep-inspection scratch {}: {err}", work.display());
    }
    report.nested = nested;
    return outcome;
}

pub(super) fn inspect_nested_entries(
    nested: NestedPackage<'_>,
    extraction: Extraction<'_>,
    out: &mut Vec<NestedArchiveInfo>,
) -> Result<(), AppError>
{
    let NestedPackage {
        package,
        entries,
        depth,
    } = nested;
    let Extraction { work, budget, shape_rules } = extraction;
    if depth > DEEP_INSPECT_MAX_DEPTH
    {
        return Ok(());
    }
    for (index, entry) in entries
        .iter()
        .filter(|entry| !entry.is_dir && is_nested_archive_entry(&entry.path))
        .enumerate()
    {
        let Some(file_name) = Path::new(&entry.path).file_name() else {
            continue;
        };
        let dir = work.join(format!("d{depth}-{index}"));
        if let Err(err) = fs::create_dir_all(&dir)
        {
            log_warn!("could not prepare deep-inspection dir for {}: {err}", entry.path);
            continue;
        }
        let inner_file = dir.join(file_name);
        if let Err(err) = extract_archive_entry_to_file(package, &entry.path, &inner_file, budget)
        {
            log_warn!("deep inspection skipped {}: {err}", entry.path);
            continue;
        }
        let inner_entries = match list_archive_entries(&inner_file)
        {
            Ok(entries) => entries,
            Err(err) => {
                log_warn!("deep inspection could not list {}: {err}", entry.path);
                continue;
            }
        };
        out.push(NestedArchiveInfo {
            path: entry.path.clone(),
            depth,
            shape: classify_package_shape(&inner_entries, shape_rules),
            entry_count: inner_entries.len(),
            bytes: entry.size,
        });
        inspect_nested_entries(
        NestedPackage { package: &inner_file, entries: &inner_entries, depth: depth.saturating_add(1) },
        Extraction { work: &dir, budget, shape_rules },
        out,
    )?;
    }
    return Ok(());
}
