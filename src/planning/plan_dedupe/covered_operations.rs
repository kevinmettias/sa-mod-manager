//! Dropping an operation whose files a broader enclosing operation already places at the same destinations.

use crate::prelude::BTreeMap;
use crate::prelude::InstallOperation;
use crate::prelude::PackageReport;
use crate::prelude::TargetKind;
use super::{operation_placements, operation_source_key};

/// A plan can carry both a whole-folder operation and narrower operations for
/// content inside it. Two shapes produce this: ENB's readme sentence copies
/// `WrapperVersion` to the game root while the engine-file routing also makes
/// each `enb*.fx` its own root, and a readme that names both `update` and its
/// `update/common` subfolder yields a folder root plus two redundant children.
/// When a broader operation places every file the narrower one would place at
/// exactly the same destination, the narrower operation is duplicate work that
/// repeats in the journal; keep the broader one and drop the copy.
///
/// Only a strictly enclosing source can cover another operation, so two
/// operations that happen to place the same files identically never drop each
/// other. Bootstrap operations are journaled as blocked and never place a file.
pub(crate) fn collapse_covered_operations(
    operations: &mut Vec<InstallOperation>,
    report: &PackageReport,
)
{
    let placements: Vec<Option<BTreeMap<String, String>>> = operations
        .iter()
        .map(|operation| {
            if matches!(operation.target_kind, TargetKind::Bootstrap)
            {
                return None;
            }
            let placed = operation_placements(operation, report);
            return if placed.is_empty() { None } else { Some(placed) };
        })
        .collect();
    let sources: Vec<String> = operations.iter().map(operation_source_key).collect();
    let mut kept = Vec::with_capacity(operations.len());
    for (index, operation) in operations.drain(..).enumerate()
    {
        let Some(own) = &placements[index] else {
            kept.push(operation);
            continue;
        };
        let covered = placements.iter().enumerate().any(|(other, candidate)| {
            let Some(candidate) = candidate else {
                return false;
            };
            let encloses = sources[other] != sources[index]
                && (sources[other] == "."
                    || sources[index].starts_with(&(sources[other].clone() + "/")));
            if !encloses
            {
                return false;
            }
            return own.iter().all(|(file, destination)| {
                candidate
                    .get(file)
                    .is_some_and(|placed| placed == destination)
            });
        });
        if !covered
        {
            kept.push(operation);
        }
    }
    *operations = kept;
}
