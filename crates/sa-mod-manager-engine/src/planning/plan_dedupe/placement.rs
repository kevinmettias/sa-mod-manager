//! Where each package file an operation copies lands, and the normalized source and target keys operations are compared by.

use crate::prelude::BTreeMap;
use crate::prelude::InstallOperation;
use crate::prelude::PackageReport;
use crate::prelude::file_name;
use crate::prelude::normalize_path;

/// Every package file this operation copies, mapped to its final destination.
/// A file source places its own name under the target; a folder source places
/// each file at its path relative to the folder.
pub(super) fn operation_placements(
    operation: &InstallOperation,
    report: &PackageReport,
) -> BTreeMap<String, String>
{
    let source = operation_source_key(operation);
    let target = operation_target_key(operation);
    let mut placements = BTreeMap::new();
    for entry in report.entries.iter().filter(|entry| !entry.is_dir)
    {
        let file = normalize_path(&entry.path).to_ascii_lowercase();
        let relative = if source == "."
        {
            Some(file.clone())
        }
        else if file == source
        {
            Some(file_name(&file).to_string())
        }
        else
        {
            file.strip_prefix(&(source.clone() + "/"))
                .map(str::to_string)
        };
        let Some(relative) = relative else {
            continue;
        };
        let destination = normalize_path(&format!("{target}/{relative}")).to_ascii_lowercase();
        placements.insert(file, destination);
    }
    return placements;
}

pub(super) fn operation_source_key(operation: &InstallOperation) -> String
{
    return normalize_path(&operation.source_root).to_ascii_lowercase();
}

pub(super) fn operation_target_key(operation: &InstallOperation) -> String
{
    return normalize_path(&operation.target_root.display().to_string()).to_ascii_lowercase();
}
