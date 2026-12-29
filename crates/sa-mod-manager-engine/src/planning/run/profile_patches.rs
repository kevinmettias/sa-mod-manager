//! Rendering a profile's line patches against the materialized files and journaling the edits.

use super::super::copy_journal::apply_generated_bytes_with_journal;
use super::super::patches::{PatchOperation, apply_byte_patches};
use super::{RunPaths, log_warn, log_info, BTreeMap, Path, fs, AppError, parse_profile_patches, path_from_package_root, Write, escape_value, CopyJournalContext, LinePatch, ErrorContext, decode_text_with_encoding, apply_line_patches, encode_text_strict};

/// One profile patch rendered against the file now at `dest`: the bytes to
/// write when it changed anything, in the file's own encoding. A run and an
/// environment build both render through here, so both deploy the same file.
pub struct RenderedProfilePatch
{
    pub content: Option<Vec<u8>>,
    pub applied: usize,
    pub unmatched: Vec<String>,
}

/// Apply the profile's line patches to the materialized files. Patches are
/// adapter-neutral: a target path plus ordered line operations. Encoding is
/// preserved (a UTF-16 config stays UTF-16), unmatched matches are journaled,
/// and the edit goes through the same backup/journal path as a copy so cleanup
/// restores the pre-run file.
pub(super) fn apply_profile_patches_for_run(
    profile_extra: &BTreeMap<String, serde_json::Value>,
    paths: RunPaths<'_>,
    journal: &mut fs::File,
) -> Result<(), AppError>
{
    let RunPaths { game_root, backup_root, ledger } = paths;
    let patches = parse_profile_patches(profile_extra)?;
    for (target, operations) in patches
    {
        let relative = path_from_package_root(&target)?;
        let dest = game_root.join(&relative);
        // A shared profile carries its patches; one aimed at the manager's own
        // records (the active profile, a mod's source or targets) is refused.
        if crate::reporting::is_in_state_directory(&dest, game_root)
        {
            writeln!(
                journal,
                "blocked_state={}|{}",
                escape_value(&target),
                escape_value(&dest.display().to_string())
            )?;
            log_warn!("patch target is the manager's own state, skipped: {target}");
            continue;
        }
        // A strategy may have put the file into an archive: the patch then
        // edits the copy that goes there.
        let archived = ledger.deciding(&relative).map(|owed| return owed.edit.payload);
        let holder = archived.as_ref().unwrap_or(&dest);
        if !holder.is_file()
        {
            writeln!(journal, "patch_missing={}", escape_value(&target))?;
            log_warn!("patch target missing, skipped: {target}");
            continue;
        }
        let rendered = render_profile_patch(holder, &target, &operations)?;
        for unmatched in &rendered.unmatched
        {
            writeln!(
                journal,
                "patch_unmatched={}|{}",
                escape_value(&target),
                escape_value(unmatched)
            )?;
            log_warn!("patch matched nothing in {target}: {unmatched}");
        }
        let Some(content) = rendered.content else {
            continue;
        };
        if !ledger.owe_generated(game_root, &relative, &content)?
        {
            let mut context = CopyJournalContext {
                game_root,
                backup_root,
                journal,
                deployment: crate::planning::DeploymentExecution::for_generated_files(),
                ledger,
            };
            apply_generated_bytes_with_journal(&content, &dest, &mut context)?;
        }
        writeln!(
            journal,
            "patch_applied={}|{}",
            escape_value(&target),
            rendered.applied
        )?;
        log_info!("patched {target}: {} edit(s)", rendered.applied);
    }
    return Ok(());
}

pub fn render_profile_patch(
    dest: &Path,
    target: &str,
    operations: &[LinePatch],
) -> Result<RenderedProfilePatch, AppError>
{
    let bytes = fs::read(dest).with_context(|| format!("read patch target {}", dest.display()))?;
    let edited = apply_byte_patches(&bytes, operations);
    if operations.iter().all(|patch| return patch.operation == PatchOperation::ReplaceBytes)
    {
        // Such a file is no text, and is not read as one.
        let content = (edited.bytes != bytes).then_some(edited.bytes);
        return Ok(RenderedProfilePatch { content, applied: edited.applied, unmatched: edited.unmatched });
    }
    let decoded = decode_text_with_encoding(&edited.bytes);
    let outcome = apply_line_patches(&decoded.text, operations);
    let content = if outcome.text == decoded.text
    {
        (edited.bytes != bytes).then_some(edited.bytes)
    }
    else
    {
        Some(encode_text_strict(&outcome.text, decoded.encoding).map_err(|detail| {
            AppError::Usage(format!("cannot apply profile patch to {target}: {detail}"))
        })?)
    };
    return Ok(RenderedProfilePatch {
        content,
        applied: edited.applied.saturating_add(outcome.applied),
        unmatched: [edited.unmatched, outcome.unmatched].concat(),
    });
}
