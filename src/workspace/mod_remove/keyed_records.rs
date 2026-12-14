//! The display record and notes keyed by the removed mod's id, forgotten so a later mod under that id does not inherit them.

use super::{Path, ModRemoval, AppError, state_directory};

/// Drop the mod's presentation record and the owner's notes, which are keyed
/// by its id: left behind, the next mod imported under that id would inherit
/// them. The files are copied to the trash first so the records stay recoverable.
pub(super) fn forget_mod_records(game_root: &Path, removal: &mut ModRemoval) -> Result<(), AppError>
{
    let state = state_directory(game_root);
    let mut records = super::super::display_meta::read_display_meta(&state);
    let mut meta = super::super::mod_meta::read_mod_meta(&state);
    let has_record = records.contains_key(&removal.id);
    let has_meta = meta.contains_key(&removal.id);
    if !has_record && !has_meta
    {
        return Ok(());
    }
    let mut paths = Vec::new();
    if has_record
    {
        paths.push(super::super::display_meta::display_meta_path(&state));
    }
    if has_meta
    {
        paths.push(super::super::mod_meta::mod_meta_path(&state));
    }
    if let Some(batch) = crate::workspace::trash::copy_paths_to_trash(game_root, "mod-records", &paths)?
    {
        removal.trash_batches.push(batch);
    }
    if records.remove(&removal.id).is_some()
    {
        super::super::display_meta::write_display_meta(&state, &records)?;
    }
    if meta.remove(&removal.id).is_some()
    {
        super::super::mod_meta::write_mod_meta(&state, &meta)?;
    }
    return Ok(());
}
