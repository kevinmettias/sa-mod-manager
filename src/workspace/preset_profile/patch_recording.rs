//! Record one mixed setting as a set-key profile patch.

use crate::planning::LinePatch;
use crate::prelude::{AddProfilePatch, AppError, add_profile_patch};
use std::path::Path;

pub(super) fn record_preset_patch(
    game_root: &Path,
    profile: &str,
    target: &str,
    patch: &LinePatch,
) -> Result<(), AppError>
{
    add_profile_patch(AddProfilePatch {
        game_root,
        profile_name: profile,
        target,
        operation: "set-key",
        match_text: None,
        line: None,
        key: patch.key.as_deref(),
        value: patch.value.as_deref(),
        section: patch.section.as_deref(),
    })?;
    return Ok(());
}
