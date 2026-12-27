//! Folders the readme names as one install root, with the destination kind each sentence gives it.

use super::{TargetKind, PlanReadmeContext, ReadmeAction, normalize_path, is_source_file, readme_target_kind};

/// A content root needs at least two indexed files to be a directory candidate.
pub(in crate::planning::build) const MIN_INDEXED_FILES: usize = 2;

/// A folder the author names as one install root, with the destination kind the
/// sentence gives it. Per-file sentences inside such a folder are notes about
/// one file, not a competing placement: without this the note dismantles the
/// author's folder into one operation per file.
pub(in crate::planning::build) struct ReadmeFolderRoot
{
    pub(in crate::planning::build) source: String,
    pub(in crate::planning::build) kind: TargetKind,
}

pub(in crate::planning::build) fn readme_folder_roots(context: &PlanReadmeContext<'_>) -> Vec<ReadmeFolderRoot>
{
    let mut roots = Vec::new();
    for instruction in &context.report.readme_instructions
    {
        if !matches!(instruction.action, ReadmeAction::Copy)
            || instruction.confidence < context.auto_confidence
        {
            continue;
        }
        let (Some(source), Some(target)) = (instruction.source.as_deref(), instruction.target.as_deref())
        else
        {
            continue;
        };
        let source = normalize_path(source);
        // A whole-package sentence ("extract everything") is generic guidance,
        // and one file is not a folder.
        if source == "." || is_source_file(&source, &context.report.entries)
        {
            continue;
        }
        if context.index.stats(&source).file_count < MIN_INDEXED_FILES
        {
            continue;
        }
        roots.push(ReadmeFolderRoot {
            source,
            kind: readme_target_kind(context.placement, target),
        });
    }
    return roots;
}
