//! The owner's title and description for a profile, kept apart from its id.

use super::{Path, ProfileDisplay, AppError, profile_json_path, safe_name, read_profile_json, profile_display, write_profile_json, ProfileJson};

/// The owner's title/description for a profile, stored in `extra` so the id and
/// every state directory keyed by it stay unchanged.
pub(crate) fn read_profile_display(
    game_root: &Path,
    profile_name: &str,
) -> Result<ProfileDisplay, AppError>
{
    let profile_json_path_value = profile_json_path(game_root, &safe_name(profile_name));
    let profile = read_profile_json(&profile_json_path_value)?;
    return Ok(profile_display(&profile));
}

pub(crate) fn set_profile_display(
    game_root: &Path,
    profile_name: &str,
    title: Option<&str>,
    description: Option<&str>,
) -> Result<(), AppError>
{
    let safe = safe_name(profile_name);
    let path = profile_json_path(game_root, &safe);
    let mut profile = read_profile_json(&path)?;
    if let Some(title) = title
    {
        set_extra_text(&mut profile, "display_name", title);
    }
    if let Some(description) = description
    {
        set_extra_text(&mut profile, "description", description);
    }
    return write_profile_json(game_root, &profile);
}

pub(super) fn set_extra_text(profile: &mut ProfileJson, key: &str, value: &str)
{
    let trimmed = value.trim();
    if trimmed.is_empty()
    {
        profile.extra.remove(key);
        return;
    }
    profile.extra.insert(
        key.to_string(),
        serde_json::Value::String(trimmed.to_string()),
    );
}
