//! Previewing in memory what a profile's patches would do to the file a run patches.

use crate::planning::{ByteEdit, PatchOperation, apply_byte_patches};
use super::{Serialize, LineAt, Path, AppError, is_config_conflict_target, path_from_package_root, read_profile, profile_patch_operations, ErrorContext, fs, decode_text_with_encoding, apply_line_patches, config_lines_unique_to, lines_unique_to, PathBuf};

/// What a profile's patches for one target would do to the current file,
/// computed in memory: no run, no write, no backup.
#[derive(Clone, Debug, Serialize)]
pub struct PatchPreview
{
    pub profile: String,
    pub target: String,
    pub file: String,
    /// False when the file is not on disk yet; a run would journal
    /// `patch_missing` and skip it.
    pub exists: bool,
    pub operations: usize,
    pub applied: usize,
    pub unmatched: Vec<String>,
    /// Lines the patched file would contain that the current file does not.
    pub added: Vec<LineAt>,
    /// Lines the current file has that the patched file would not.
    pub removed: Vec<LineAt>,
    /// The bytes that would change in a file that is no text.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub bytes: Vec<ByteEdit>,
}

/// Apply the profile's patches for one target to the file's current content
/// and report the result. Same parser, patch engine and text decoding as a
/// run, so the preview cannot disagree with what a run would write.
pub fn preview_profile_patch(
    game_root: &Path,
    profile_name: &str,
    target: &str,
) -> Result<PatchPreview, AppError>
{
    let target = crate::reporting::normalize_game_file_path(target);
    if target.is_empty()
    {
        return Err(AppError::Usage("patch target must not be empty".to_string()));
    }
    let config_identity = is_config_conflict_target(&target);
    let relative = path_from_package_root(&target)?;
    let profile = read_profile(game_root, profile_name)?;
    let operations = profile_patch_operations(&profile.extra, &target)?;
    if operations.is_empty()
    {
        return Err(AppError::Usage(format!(
            "profile `{profile_name}` has no patches for `{target}`"
        )));
    }
    let dest = game_root.join(&relative);
    // A run applies patches after it copies the mods: when a mod deploys this
    // file, its copy is what the run patches, not the file there now.
    let base = run_patch_base(game_root, profile_name, &dest);
    let mut preview = PatchPreview {
        profile: profile_name.to_string(),
        target,
        file: dest.display().to_string(),
        exists: base.is_file(),
        operations: operations.len(),
        applied: 0,
        unmatched: Vec::new(),
        added: Vec::new(),
        removed: Vec::new(),
        bytes: Vec::new(),
    };
    if !preview.exists
    {
        return Ok(preview);
    }
    let bytes =
        fs::read(&base).with_context(|| format!("read patch target {}", base.display()))?;
    let edited = apply_byte_patches(&bytes, &operations);
    preview.applied = edited.applied;
    preview.unmatched = edited.unmatched;
    preview.bytes = edited.edits;
    if operations.iter().all(|patch| return patch.operation == PatchOperation::ReplaceBytes)
    {
        return Ok(preview);
    }
    let text = decode_text_with_encoding(&edited.bytes).text;
    let outcome = apply_line_patches(&text, &operations);
    preview.applied = preview.applied.saturating_add(outcome.applied);
    preview.unmatched.extend(outcome.unmatched);
    // A sectioned config counts each section's setting separately, matching
    // the conflict diff; a token table or loose text keeps whole-line identity.
    if config_identity
    {
        preview.added = config_lines_unique_to(&outcome.text, &text);
        preview.removed = config_lines_unique_to(&text, &outcome.text);
    }
    else
    {
        preview.added = lines_unique_to(&outcome.text, &text);
        preview.removed = lines_unique_to(&text, &outcome.text);
    }
    return Ok(preview);
}

/// The file a run patches at `dest`: the copy the winning mod deploys there,
/// or the file the game folder holds when no mod deploys one.
pub(super) fn run_patch_base(game_root: &Path, profile_name: &str, dest: &Path) -> PathBuf
{
    let key = |path: &Path| path.to_string_lossy().replace('\\', "/").to_lowercase();
    let wanted = key(dest);
    return super::super::collect_run_plan(game_root, profile_name)
        .ok()
        .and_then(|plan| {
            plan.placements
                .into_iter()
                .rev()
                .find(|placement| key(&placement.destination) == wanted)
        })
        .map(|placement| placement.source)
        .unwrap_or_else(|| dest.to_path_buf());
}
