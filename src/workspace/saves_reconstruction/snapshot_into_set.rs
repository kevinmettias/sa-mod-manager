//! Restoring a snapshot into its profile's save set while the save folder holds another set's saves.

use crate::prelude::{AppError, Path, fs, log_warn, state_directory, unix_now};
use crate::workspace::save_sets::{
    FolderHolder, ImportSaveRevision, SaveRootSource, import_save_revision, manifest_for_root,
    materialize_revision, profile_save_set, read_save_set_index,
};
use crate::workspace::saves::{SaveSnapshot, SavesOf};
use super::provenance_path;
use super::append_jsonl;
use super::snapshot_restore::{SaveRestoreResult, copy_snapshot_files};

/// The set a snapshot belongs to when the save folder is not that set's now:
/// restored into the folder, its saves would count as the other set's.
pub(super) fn set_away_from_folder(
    game_root: &Path,
    snapshot: &SaveSnapshot,
    save_root: &Path,
) -> Result<Option<String>, AppError>
{
    // Snapshots of earlier versions do not say whose saves they are: then they
    // are taken for those of the profile's set.
    let set = match &snapshot.saves_of
    {
        Some(SavesOf::Nobody) => None,
        Some(SavesOf::SaveSet(set)) => Some(set.clone()),
        None => crate::workspace::load_profile_for_edit(game_root, &snapshot.profile)
            .ok()
            .and_then(|profile| return profile_save_set(&profile)),
    };
    let Some(set) = set.filter(|set| return crate::workspace::is_save_set_present(game_root, set)) else {
        return Ok(None);
    };
    let actual = manifest_for_root(game_root, save_root, "saves")?;
    let is_away = match FolderHolder::of_folder(game_root, save_root, &actual)
    {
        Some(holder) => !holder.is(game_root, &set),
        // The player's own saves are there, which the set's would replace.
        None => snapshot.saves_of.is_some() && !actual.files.is_empty(),
    };
    return Ok(is_away.then_some(set));
}

/// Make the snapshot's saves, over the other files the set has, its newest
/// revision. The save folder stays as it is, and the set's next launch starts
/// from them.
pub(super) fn restore_into_set(
    game_root: &Path,
    snapshot: &SaveSnapshot,
    directory: &Path,
    set: &str,
) -> Result<SaveRestoreResult, AppError>
{
    let staging = state_directory(game_root)
        .join("staging")
        .join(format!("snapshot-{}-{}", std::process::id(), unix_now()));
    let stage = || -> Result<(usize, String), AppError> {
        fs::create_dir_all(&staging)?;
        if let Some(active) = read_save_set_index(game_root, set)?.active
        {
            materialize_revision(game_root, set, &active, &[SaveRootSource { label: "saves", path: &staging }])?;
        }
        let restored = copy_snapshot_files(game_root, snapshot, directory, &staging)?;
        let revision = import_save_revision(ImportSaveRevision {
            game_root,
            save_set: set,
            source_root: &staging,
            reason: "restored from a snapshot",
            source_label: "snapshot",
            label: None,
            tags: &[],
            provider: None,
            format: None,
            make_active: true,
        })?;
        return Ok((restored, revision.id));
    };
    let staged = stage();
    // A leftover copy is no reason to call a restore failed.
    if staging.is_dir()
        && let Err(err) = fs::remove_dir_all(&staging)
    {
        log_warn!("could not remove {}: {err}", staging.display());
    }
    let (restored, revision) = staged?;
    append_jsonl(
        &provenance_path(game_root, "restores.jsonl"),
        &serde_json::json!({
            "version": 1,
            "kind": "restored-into-set",
            "snapshot": snapshot.id,
            "profile": snapshot.profile,
            "restored": restored,
            "save_set": set,
            "revision": revision,
            "restored_unix": unix_now(),
        }),
    )?;
    return Ok(SaveRestoreResult {
        snapshot: snapshot.id.clone(),
        restored,
        safety_snapshot: None,
        save_set: Some(set.to_string()),
    });
}
