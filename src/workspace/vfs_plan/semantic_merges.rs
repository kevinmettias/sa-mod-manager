//! The profile's semantic merges in a mount plan: each merged file is written under the manager's state folder and takes the place of the winning copy.

use super::layered_overlay::LayeredOverlay;
use super::{AppError, Path, PathBuf, VfsFile, state_directory};
use crate::prelude::{safe_name, sha256_file, write_bytes_atomic};

/// Where merged files are kept, under the state folder's `tmp`: a plan writes
/// what it needs again, so `gc` may sweep it with the other scratch.
const MERGED_FILES_FOLDER: &str = "vfs-merged";

/// Add every merge the profile deploys, after the mods' own files, and return
/// why any other is not mounted.
///
/// As in a run, a merge takes the place of the winning copy and nothing else:
/// it hides a copy at its own path, goes into the archive the deployment
/// strategy puts the copy into, and is left out with a copy it leaves out.
pub(super) fn mount_semantic_merges(
    game_root: &Path,
    profile_name: &str,
    overlay: &mut LayeredOverlay,
) -> Result<Vec<String>, AppError>
{
    let mut notes = Vec::new();
    let context = crate::game::GameContext::resolve(game_root);
    for deployable in crate::workspace::semantic_merges_to_deploy(&context, game_root, &safe_name(profile_name))?
    {
        let relative = deployable.relative_path()?;
        let is_winner_mounted = overlay
            .deciding_file(&relative)
            .is_some_and(|winning| return deployable.is_made_from(winning));
        if !is_winner_mounted
        {
            notes.push(format!(
                "{}: the merged file is not mounted, because the game does not get the copy from {} that it replaces",
                deployable.target, deployable.winner
            ));
            continue;
        }
        let source = merged_file_path(game_root, &deployable.target, &deployable.merge.sha256)?;
        let is_written = sha256_file(&source).is_ok_and(|sha256| return sha256 == deployable.merge.sha256);
        if !is_written
        {
            write_bytes_atomic(&source, &deployable.merge.content)?;
        }
        overlay.push_generated(&relative, VfsFile {
            mod_id: deployable.winner,
            load_order: deployable.load_order,
            source: source.display().to_string(),
            target: deployable.target,
            kind: "semantic-merge".to_string(),
        });
    }
    return Ok(notes);
}

/// A merged file is named by its content, so a plan made for one launch never
/// changes the file another launch mounted.
fn merged_file_path(game_root: &Path, target: &str, sha256: &str) -> Result<PathBuf, AppError>
{
    let name = Path::new(target).file_name().ok_or_else(|| {
        return AppError::Usage(format!("semantic merge target `{target}` has no file name"));
    })?;
    // `sha256:<hex>`: the prefix cannot be part of a folder name.
    let digest = sha256.rsplit(':').next().unwrap_or(sha256);
    return Ok(state_directory(game_root)
        .join("tmp")
        .join(MERGED_FILES_FOLDER)
        .join(digest)
        .join(name));
}
