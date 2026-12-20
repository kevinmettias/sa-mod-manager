//! Splitting a whole-folder operation around inner sources routed elsewhere, so no file deploys twice.

use crate::prelude::BTreeMap;
use crate::prelude::InstallOperation;
use crate::prelude::PackageReport;
use crate::prelude::TargetKind;
use crate::prelude::file_name;
use crate::prelude::normalize_path;
use super::{operation_source_key, operation_placements};

/// An operation copying a whole folder can enclose the source of another that
/// installs the same files elsewhere: a car pack's loose models make the
/// package root (`.`) a ModLoader root while its `CLEO/` is routed to the
/// game's CLEO folder. Copied whole, the folder deployed those files a second
/// time at a second place, and a CLEO script ran twice (once by CLEO, once by
/// ModLoader's CLEO support). The enclosing operation is split into its parts
/// around the other source; every file it keeps lands exactly where the whole
/// copy put it. An inner operation placing its files where the enclosing one
/// would is already gone ([`collapse_covered_operations`]).
pub(crate) fn split_enclosing_operations(
    operations: &mut Vec<InstallOperation>,
    report: &PackageReport,
)
{
    let sources: Vec<String> = operations.iter().map(operation_source_key).collect();
    let placements: Vec<Option<BTreeMap<String, String>>> = operations
        .iter()
        .map(|operation| {
            return (!matches!(operation.target_kind, TargetKind::Bootstrap))
                .then(|| operation_placements(operation, report));
        })
        .collect();
    let mut kept = Vec::with_capacity(operations.len());
    for (operation, (placement, source)) in operations.drain(..).zip(placements.iter().zip(&sources))
    {
        let Some(own) = placement else {
            kept.push(operation);
            continue;
        };
        let elsewhere: Vec<String> = placements
            .iter()
            .zip(&sources)
            .filter(|(inner, other_source)| {
                let enclosed = *other_source != source
                    && (source == "."
                        || other_source.starts_with(&(source.clone() + "/")));
                return enclosed
                    && inner.as_ref().is_some_and(|inner| {
                        inner
                            .iter()
                            .any(|(file, destination)| own.get(file).is_some_and(|placed| placed != destination))
                    });
            })
            .map(|(_, other_source)| other_source.clone())
            .collect();
        if elsewhere.is_empty()
        {
            kept.push(operation);
            continue;
        }
        let folder = if source == "." { String::new() } else { normalize_path(&operation.source_root) };
        split_folder(&operation, &folder, SplitScope { elsewhere: &elsewhere, report }, &mut kept);
    }
    *operations = kept;
}

/// The parts of `operation`'s folder `folder` that no other operation routes:
/// each child placed at its path below the operation's own target, the way
/// the whole copy placed it, and a child holding a routed source split again.
/// What stays fixed while a folder is split: the routed sources and the report.
#[derive(Clone, Copy)]
struct SplitScope<'a>
{
    elsewhere: &'a [String],
    report: &'a PackageReport,
}

fn split_folder(
    operation: &InstallOperation,
    folder: &str,
    scope: SplitScope<'_>,
    parts: &mut Vec<InstallOperation>,
)
{
    use crate::prelude::PathBuf;
    let base = normalize_path(&operation.source_root);
    let base_parts = if base == "." || base.is_empty() { 0 } else { base.split('/').count() };
    let folder_parts = if folder.is_empty() { 0 } else { folder.split('/').count() };
    // Each child once, in its packaged spelling, with whether it is a file.
    let mut children: BTreeMap<String, (String, bool)> = BTreeMap::new();
    for entry in &scope.report.entries
    {
        let path = normalize_path(&entry.path);
        let segments: Vec<&str> = path.split('/').collect();
        let under = folder.is_empty() || path.to_ascii_lowercase().starts_with(&(folder.to_ascii_lowercase() + "/"));
        if !under
        {
            continue;
        }
        let Some(child_segments) = segments.get(..=folder_parts) else
        {
            continue;
        };
        let child = child_segments.join("/");
        let is_file = child_segments.len() == segments.len() && !entry.is_dir;
        children
            .entry(child.to_ascii_lowercase())
            .and_modify(|(_, file)| *file &= is_file)
            .or_insert((child, is_file));
    }
    for (key, (child, is_file)) in children
    {
        if scope.elsewhere.contains(&key)
        {
            continue;
        }
        if scope.elsewhere.iter().any(|routed| routed.starts_with(&(key.clone() + "/")))
        {
            split_folder(operation, &child, scope, parts);
            continue;
        }
        // The readme beside the split folders documents them; copied whole the
        // folder carried it along, but split out it is no root of its own.
        if is_file && crate::reporting::is_readme_name(file_name(&key))
        {
            continue;
        }
        let files: Vec<&crate::prelude::PackageEntry> = scope.report
            .entries
            .iter()
            .filter(|entry| {
                let path = normalize_path(&entry.path).to_ascii_lowercase();
                return !entry.is_dir && (path == key || path.starts_with(&(key.clone() + "/")));
            })
            .collect();
        if files.is_empty()
        {
            continue;
        }
        // Below the operation's source; a file lands in the folder holding it.
        let relative: Vec<&str> = child.split('/').skip(base_parts).collect();
        let depth = if is_file { relative.len().saturating_sub(1) } else { relative.len() };
        let mut target: PathBuf = operation.target_root.clone();
        for segment in relative.iter().take(depth)
        {
            target.push(segment);
        }
        parts.push(InstallOperation {
            source_root: child,
            target_kind: operation.target_kind.clone(),
            target_root: target,
            file_count: files.len(),
            total_bytes: files.iter().map(|entry| entry.size).sum(),
            notes: operation.notes.clone(),
            optional: operation.optional,
        });
    }
}
