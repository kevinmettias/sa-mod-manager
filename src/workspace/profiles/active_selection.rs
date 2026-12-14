//! The marker that records which profile is active for a game folder.

use super::{Path, read_capped, safe_name, AppError, ensure_state, profile_json_path, before_game_state_write, StateWriteKind, write_text_atomic, PathBuf, state_directory};

pub(super) const ACTIVE_PROFILE_MARKER_MAX_BYTES: u64 = 64 * 1024;

/// The profile selected as active for this game folder, or `default` when none
/// has been chosen. Infallible: a missing or unreadable marker falls back to
/// `default`.
pub(crate) fn read_active_profile(game_root: &Path) -> String
{
    // The marker holds only a profile name; cap the read so a corrupt/oversized
    // marker falls back to `default` instead of being slurped whole.
    return match read_capped(
        &active_profile_path(game_root),
        ACTIVE_PROFILE_MARKER_MAX_BYTES,
    )
    {
        // literal: allow domain threshold is documented by the surrounding code
        Ok(text) => {
            let name = text.trim();
            if name.is_empty()
            {
                crate::settings::configured_default_profile()
            }
            else
            {
                safe_name(name)
            }
        }
        // No active profile selected yet: fall back to the configured default.
        Err(_) => crate::settings::configured_default_profile(),
    };
}

pub(crate) fn set_active_profile(game_root: &Path, name: &str) -> Result<(), AppError>
{
    ensure_state(game_root)?;
    let safe = safe_name(name);
    if !profile_json_path(game_root, &safe).exists()
    {
        return Err(AppError::Usage(format!("profile json not found: {safe}")));
    }
    before_game_state_write(game_root, "active-profile", StateWriteKind::Routine)?;
    write_text_atomic(&active_profile_path(game_root), &format!("{safe}\n"))?;
    println!("active profile: {safe}");
    return Ok(());
}

pub(super) fn active_profile_path(game_root: &Path) -> PathBuf
{
    return state_directory(game_root).join("active-profile");
}
