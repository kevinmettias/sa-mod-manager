//! The coarse operations a more specific readme instruction replaces, absorbs or confirms.

use super::{InstallOperation, Path, is_same_source_root, is_same_target_root, is_strictly_contained_by_source, InstallCandidate, is_path_under_folder, normalize_path, PlanReadmeContext, is_source_file, TargetKind};

/// Remove the other candidate placements of a source the readme names as one
/// destination: the same folder cannot be both mirrored to the game root and
/// sandboxed under the loader when the author says where it goes.
pub(in crate::planning::build) fn drop_alternative_source_operations(
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
    source: &str,
    keep_root: &Path,
)
{
    operations.retain(|operation| {
        if !is_same_source_root(&operation.source_root, source)
            || is_same_target_root(&operation.target_root, keep_root)
        {
            return true;
        }
        warnings.push(format!(
            "readme instruction consolidates {source}: dropped an alternative placement to {}",
            operation.target_root.display()
        ));
        return false;
    });
}

/// A confirmed author folder root absorbs the finer splits inside it whose
/// destination differs; the folder copy already carries those files.
pub(in crate::planning::build) fn absorb_refined_operations(
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
    source: &str,
    target_root: &Path,
)
{
    let absorbed: Vec<usize> = operations
        .iter()
        .enumerate()
        .filter(|(_, operation)| {
            is_strictly_contained_by_source(source, &operation.source_root)
                && !is_same_target_root(&operation.target_root, target_root)
        })
        .map(|(candidate_index, _)| candidate_index)
        .collect();
    if absorbed.is_empty()
    {
        return;
    }
    drop_refined_operations(
        operations,
        warnings,
        &absorbed,
        &format!("the author's folder root {source}"),
    );
}

/// Remove the coarse operations a more specific readme instruction replaces,
/// reporting each removal so the plan explains why it changed.
/// Whether an operation's payload lies inside the author's named folder: it is
/// the folder, a child of it, or a parent whose candidate files all sit under
/// the folder (a language wrapper around the folder's own files).
pub(in crate::planning::build) fn is_operation_payload_within_folder(
    operation_source: &str,
    folder: &str,
    candidates: &[InstallCandidate],
) -> bool
{
    if is_same_source_root(operation_source, folder)
        || is_strictly_contained_by_source(folder, operation_source)
    {
        return true;
    }
    if !is_strictly_contained_by_source(operation_source, folder)
    {
        return false;
    }
    let Some(candidate) = candidates
        .iter()
        .find(|candidate| is_same_source_root(&candidate.source_root, operation_source))
    else
    {
        return false;
    };
    return candidate
        .file_paths
        .iter()
        .all(|path| is_path_under_folder(&normalize_path(path), folder));
}

pub(in crate::planning::build) fn drop_refined_operations(
    operations: &mut Vec<InstallOperation>,
    warnings: &mut Vec<String>,
    refined: &[usize],
    relationship: &str,
)
{
    let mut kept = Vec::with_capacity(operations.len());
    for (index, operation) in std::mem::take(operations).into_iter().enumerate()
    {
        if refined.contains(&index)
        {
            warnings.push(format!(
                "readme instruction refines {} with {relationship}",
                operation.source_root
            ));
            continue;
        }
        kept.push(operation);
    }
    *operations = kept;
}

/// The coarse roots a readme sentence would narrow, and the one file and
/// destination it names.
pub(in crate::planning::build) struct RefinedSandboxCheck<'a>
{
    pub(in crate::planning::build) refined: &'a [usize],
    pub(in crate::planning::build) source: &'a str,
    pub(in crate::planning::build) target_root: &'a Path,
}

/// Whether a sentence naming one file inside coarse `ModLoader` roots restates
/// where those roots already load it ("copy handling.cfg to your data
/// folder"): the loader reads that file by name anywhere in the mod folder,
/// and the sentence's destination is inside the same folder. Narrowing the
/// install to the named file would drop the folder's other files.
pub(in crate::planning::build) fn is_loaded_by_name_where_it_lies(
    context: &PlanReadmeContext<'_>,
    operations: &[InstallOperation],
    check: &RefinedSandboxCheck<'_>,
) -> bool
{
    if !context.placement.has_modloader_runtime()
        || !is_source_file(check.source, &context.report.entries)
        || !crate::game_strategies::is_loose_loader_data_file_with(true, check.source)
    {
        return false;
    }
    return check.refined.iter().all(|index| {
        return operations.get(*index).is_some_and(|coarse| {
            return context.placement.is_loader_destination(&coarse.target_kind)
                && check.target_root.starts_with(&coarse.target_root);
        });
    });
}
