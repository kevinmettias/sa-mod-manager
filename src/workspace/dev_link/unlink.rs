//! Stopping use of a dev folder: dropping it from one profile, or removing the package everywhere.

use crate::prelude::{AppError, safe_name, state_directory};
use super::super::profiles::{load_profile_for_edit, write_profile_json};
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DevUnlinkReport
{
    pub(crate) id: String,
    /// Profiles the package was removed from.
    pub(crate) profiles: Vec<String>,
    /// The local package record and its mod config were moved to trash.
    pub(crate) package_removed: bool,
}

/// Stop using a dev folder. With `profile`, only that profile's membership is
/// removed (the package and its config stay usable elsewhere). Without it, the
/// package is removed from every profile and its record/config move to the
/// manager trash. The developer's source folder is never touched.
pub(crate) fn unlink_dev_package(
    game_root: &Path,
    package_id: &str,
    profile: Option<&str>,
) -> Result<DevUnlinkReport, AppError>
{
    let id = safe_name(package_id);
    // Unlinking rewrites profiles and, unlinked everywhere, moves the mod's
    // config to the trash: never under a live run that is reading them. Held
    // here, so every caller (the command line and the UI alike) waits.
    let _run_lock = crate::planning::acquire_run_lock(game_root)?;
    let state = state_directory(game_root);
    let package_dir = state.join("local-packages").join(&id);
    // Only a linked local package (a dev link or an adopted folder) is
    // unlinked. Any other id is an imported mod, whose removal is `mod remove`;
    // unlinking it would drop it from every profile and orphan its library copy.
    if !package_dir.is_dir()
    {
        return Err(AppError::Usage(format!(
            "`{id}` is not a linked local package; remove an imported mod with `mod remove {id}`"
        )));
    }
    let Some(name) = profile
    else
    {
        // Forgetting a linked package everywhere is removing that mod: every
        // profile drops it (each rewritten profile kept in the trash), its
        // record and config go to the trash, and the title and notes keyed by
        // its id are forgotten. Its source never lives in the library, so the
        // developer's folder is not touched.
        let removal = super::super::mod_remove::remove_mod(game_root, &id, super::super::mod_remove::LibraryRetention::Keep)?;
        return Ok(DevUnlinkReport {
            id,
            profiles: removal.profiles,
            package_removed: true,
        });
    };
    // One profile only: the package and its config stay usable elsewhere.
    let name = safe_name(name);
    let mut loaded = load_profile_for_edit(game_root, &name)?;
    let removed_slots = super::super::separators::shown_slots(&loaded.mods, |entry| entry.id == id);
    if removed_slots.is_empty()
    {
        return Err(AppError::Usage(format!(
            "local package `{id}` is not linked to profile `{name}`"
        )));
    }
    loaded.mods.retain(|entry| entry.id != id);
    write_profile_json(game_root, &loaded)?;
    super::super::separators::shift_separators_after_removal(&state, &name, &removed_slots)?;
    return Ok(DevUnlinkReport {
        id,
        profiles: vec![name],
        package_removed: false,
    });
}
