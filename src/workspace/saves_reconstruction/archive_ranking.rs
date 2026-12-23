//! Timestamp inference: mod archives whose modification time plausibly predates a save, ranked by closeness.

use crate::prelude::{AppError, OsStr, Path, PathBuf, Serialize, collect_files_recursive, fs};
use super::{SaveProfileRecord, profile_for_save};

/// One archive whose modification time plausibly predates the save. This is
/// inference from timestamps, not a record of what the save actually saw.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct ReconstructionCandidate
{
    pub(crate) archive: String,
    pub(crate) modified_unix: u64,
    pub(crate) delta_seconds: u64,
    pub(crate) confidence: String,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct SaveReconstruction
{
    pub(crate) save: String,
    pub(crate) save_mtime_unix: u64,
    pub(crate) known_profile: Option<SaveProfileRecord>,
    pub(crate) candidates: Vec<ReconstructionCandidate>,
    /// Always true: candidates are timestamp inference, never a saved record.
    pub(crate) inference: bool,
}

/// Rank archives under `mod_roots` whose mtime is at or before the save's, by
/// closeness to the save time. Explicitly labeled inference.
pub(crate) fn reconstruct_save(
    game_root: &Path,
    query: &str,
    mod_roots: &[PathBuf],
) -> Result<SaveReconstruction, AppError>
{
    let known_profile = profile_for_save(game_root, query);
    let save_mtime = save_reference_mtime(query, known_profile.as_ref())?;
    let mut candidates = Vec::new();
    for root in mod_roots
    {
        let Ok(files) = collect_files_recursive(root) else {
            continue;
        };
        for file in files
        {
            let Some(extension) = file.extension().and_then(OsStr::to_str) else {
                continue;
            };
            // extension-vocabulary: allow: generic archive container formats the host scans
            if !matches!(
                extension.to_ascii_lowercase().as_str(),
                "zip" | "7z" | "rar" | "wrap"
            )
            {
                continue;
            }
            let Ok(metadata) = fs::metadata(&file) else {
                continue;
            };
            let modified_unix = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            if modified_unix > save_mtime.saturating_add(RECONSTRUCT_FUTURE_SLACK_SECONDS)
            {
                continue;
            }
            let delta_seconds = save_mtime.saturating_sub(modified_unix);
            candidates.push(ReconstructionCandidate {
                archive: file.display().to_string(),
                modified_unix,
                delta_seconds,
                confidence: reconstruction_confidence(delta_seconds).to_string(),
            });
        }
    }
    candidates.sort_by(|left, right| {
        left.delta_seconds
            .cmp(&right.delta_seconds)
            .then_with(|| left.archive.cmp(&right.archive))
    });
    candidates.truncate(RECONSTRUCT_MAX_CANDIDATES);
    return Ok(SaveReconstruction {
        save: query.to_string(),
        save_mtime_unix: save_mtime,
        known_profile,
        candidates,
        inference: true,
    });
}

const RECONSTRUCT_FUTURE_SLACK_SECONDS: u64 = 5 * 60;
const RECONSTRUCT_MAX_CANDIDATES: usize = 50;
const RECONSTRUCT_HIGH_SECONDS: u64 = 6 * 60 * 60;
const RECONSTRUCT_MEDIUM_SECONDS: u64 = 48 * 60 * 60;

fn save_reference_mtime(
    query: &str,
    known: Option<&SaveProfileRecord>,
) -> Result<u64, AppError>
{
    if let Ok(metadata) = fs::metadata(query)
        && metadata.is_file()
    {
        let modified = metadata
            .modified()
            .map_err(|err| AppError::Tool(format!("read save mtime: {err}")))?;
        return Ok(modified
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0));
    }
    if let Some(record) = known
        && record.mtime_unix > 0
    {
        return Ok(record.mtime_unix);
    }
    return Err(AppError::Usage(format!(
        "save `{query}` is neither a file nor a recorded save; pass the save file path"
    )));
}

fn reconstruction_confidence(delta_seconds: u64) -> &'static str
{
    if delta_seconds <= RECONSTRUCT_HIGH_SECONDS
    {
        return "high";
    }
    if delta_seconds <= RECONSTRUCT_MEDIUM_SECONDS
    {
        return "medium";
    }
    return "low";
}
