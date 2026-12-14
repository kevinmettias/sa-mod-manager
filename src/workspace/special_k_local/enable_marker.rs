//! The per-profile marker file that records the local wrapper is turned on.

use super::{Path, PathBuf, state_directory, safe_name, AppError, ErrorContext, fs, LOCAL_PROXY, LOCAL_CONFIG, write_text_atomic};

/// The marker recording that this profile asked for the local wrapper.
pub(super) const LOCAL_MARKER_VERSION: u32 = 1;

pub(super) fn local_marker_path(game_root: &Path, profile_name: &str) -> PathBuf
{
    return state_directory(game_root)
        .join("special-k")
        .join(format!("{}.json", safe_name(profile_name)));
}

pub(super) fn is_local_enabled(game_root: &Path, profile_name: &str) -> bool
{
    return local_marker_path(game_root, profile_name).is_file();
}

pub(super) fn set_local_marker(
    game_root: &Path,
    profile_name: &str,
    state: LocalMarker,
) -> Result<(), AppError>
{
    let path = local_marker_path(game_root, profile_name);
    if state.is_absent()
    {
        if path.is_file()
        {
            fs::remove_file(&path)
                .with_context(|| format!("remove {}", path.display()))?;
        }
        return Ok(());
    }
    if let Some(parent) = path.parent()
    {
        fs::create_dir_all(parent)?;
    }
    let document = serde_json::json!({
        "version": LOCAL_MARKER_VERSION,
        "proxy": LOCAL_PROXY,
        "config": LOCAL_CONFIG,
    });
    let text = serde_json::to_string_pretty(&document)
        .map_err(|err| AppError::Tool(format!("serialize Special K marker: {err}")))?;
    return write_text_atomic(&path, &format!("{text}\n"));
}

/// Whether the local marker file is being created or removed.
#[derive(Clone, Copy)]
pub(super) enum LocalMarker
{
    Present,
    Absent,
}

impl LocalMarker
{
    pub(super) fn is_absent(self) -> bool
    {
        return matches!(self, LocalMarker::Absent);
    }
}
