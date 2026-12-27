//! The edited archives a profile's mounts show: each is a copy in the manager's state folder, built when something it is made from changed and kept otherwise.

use std::time::SystemTime;
use super::overwrite_root::FINGERPRINT_PREFIX_BYTES;
use super::{AppError, Path, PathBuf, Serialize, cached_content_hash, flush_hash_cache, fs, log_info, log_warn, safe_name, sha256_file, state_directory};
use super::super::vfs_plan::{VfsEditedArchive, VfsMountPlan};
use crate::planning::{DeploymentExecution, temporary_sibling};
use crate::prelude::{Deserialize, ErrorContext, write_text_atomic};
use crate::workspace::{ArchiveEdit, sha256_bytes, write_edited_archive};

/// Where the copies are kept, under the state folder's `tmp` with one folder
/// for each profile. A launch builds what it needs again, so `gc` may sweep
/// them with the other scratch.
const COPIES_FOLDER: &str = "vfs-archives";

/// The file beside each copy that says what it was made from.
const RECORD_FILE: &str = "made-from.json";

/// An edited copy a launch can mount.
#[derive(Debug)]
pub(super) struct EditedCopy
{
    /// The archive's path in the game.
    pub(super) target: String,
    pub(super) path: PathBuf,
    /// Its size and time before the game could reach it.
    stamp: Option<(u64, SystemTime)>,
}

/// Everything the bytes of a copy depend on. A copy made from anything else is
/// not used.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Recipe
{
    target: String,
    archive_sha256: String,
    /// The strategy, its plugin, and the plugins that rewrite the game's
    /// archives, so an updated package builds the copies again.
    strategy: Option<String>,
    edits: Vec<RecipeEdit>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct RecipeEdit
{
    entry: String,
    payload_sha256: String,
}

/// The record beside a finished copy, written after it.
#[derive(Clone, Debug, Serialize, Deserialize)]
struct CopyRecord
{
    recipe: Recipe,
    /// The copy's own hash: a game can write into a mounted archive.
    sha256: String,
}

impl EditedCopy
{
    fn at(target: &str, path: PathBuf) -> Self
    {
        let stamp = file_stamp(&path);
        return Self { target: target.to_string(), path, stamp };
    }

    /// Whether the file is no longer the one the launch mounted.
    pub(super) fn is_changed(&self) -> bool
    {
        return self.stamp.is_none() || file_stamp(&self.path) != self.stamp;
    }
}

/// The edited copy of every archive the plan changes, in the plan's order.
/// Copies this profile no longer uses are removed. The caller holds the run
/// lock: a run changes the game's archives, and another launch of the profile
/// removes copies.
///
/// The game's archives, the mod library and the mods' files are only read.
pub(super) fn prepare_edited_copies(game_root: &Path, plan: &VfsMountPlan) -> Result<Vec<EditedCopy>, AppError>
{
    let folder = state_directory(game_root)
        .join("tmp")
        .join(COPIES_FOLDER)
        .join(safe_name(&plan.profile));
    let mut copies = Vec::with_capacity(plan.archives.len());
    if !plan.archives.is_empty()
    {
        let deployment = DeploymentExecution::for_game(game_root)?;
        for archive in &plan.archives
        {
            copies.push(prepare_copy(game_root, &deployment, &folder, archive)?);
        }
        if let Err(err) = flush_hash_cache(game_root)
        {
            log_warn!("could not keep the hashes of the edited archives: {err}");
        }
    }
    remove_unused(&folder, &copies);
    return Ok(copies);
}

/// The archives the game wrote into while it ran, by their path in the game.
pub(super) fn archives_changed_in_play(copies: &[EditedCopy]) -> Vec<String>
{
    return copies
        .iter()
        .filter(|copy| return copy.is_changed())
        .map(|copy| {
            return format!(
                "edited archive {}: it changed during the session; the next launch makes it again from the mods, without that change",
                copy.target
            );
        })
        .collect();
}

fn prepare_copy(
    game_root: &Path,
    deployment: &DeploymentExecution,
    folder: &Path,
    archive: &VfsEditedArchive,
) -> Result<EditedCopy, AppError>
{
    let name = Path::new(&archive.target).file_name().ok_or_else(|| {
        return AppError::Usage(format!("edited archive `{}` has no file name", archive.target));
    })?;
    let recipe = recipe_of(game_root, deployment, archive)?;
    // Named by its recipe, so making a copy for one launch never changes the
    // file another launch mounted.
    let home = folder.join(recipe_digest(&recipe)?);
    let copy = home.join(name);
    if is_current(game_root, &recipe, &home, &copy)
    {
        return Ok(EditedCopy::at(&archive.target, copy));
    }
    fs::create_dir_all(&home).with_context(|| format!("create {}", home.display()))?;
    let staged = temporary_sibling(&copy);
    if staged.exists()
    {
        fs::remove_file(&staged).with_context(|| format!("remove stale staged file {}", staged.display()))?;
    }
    let edits: Vec<ArchiveEdit<'_>> = archive
        .edits
        .iter()
        .map(|edit| return ArchiveEdit { entry: &edit.entry, payload: Path::new(&edit.payload) })
        .collect();
    write_edited_archive(deployment.game_plugins(), Path::new(&archive.archive), &edits, &staged).map_err(|err| {
        return err.context(format!("put {} mod file(s) into {}", edits.len(), archive.target));
    })?;
    let sha256 = sha256_file(&staged)?;
    sa_mod_manager_file_system::replace_with_staged(&staged, &copy)
        .with_context(|| format!("move the edited archive to {}", copy.display()))?;
    let record = serde_json::to_string_pretty(&CopyRecord { recipe, sha256 })
        .map_err(|err| return AppError::Tool(format!("serialize the edited archive's record: {err}")))?;
    write_text_atomic(&home.join(RECORD_FILE), &format!("{record}\n"))?;
    log_info!("made an edited copy of {} with {} mod file(s)", archive.target, edits.len());
    return Ok(EditedCopy::at(&archive.target, copy));
}

fn recipe_of(
    game_root: &Path,
    deployment: &DeploymentExecution,
    archive: &VfsEditedArchive,
) -> Result<Recipe, AppError>
{
    let mut edits = Vec::with_capacity(archive.edits.len());
    for edit in &archive.edits
    {
        edits.push(RecipeEdit {
            entry: edit.entry.clone(),
            payload_sha256: cached_content_hash(game_root, Path::new(&edit.payload))?,
        });
    }
    return Ok(Recipe {
        target: archive.target.clone(),
        archive_sha256: cached_content_hash(game_root, Path::new(&archive.archive))?,
        strategy: deployment.identity(),
        edits,
    });
}

/// The folder name of a copy. The record holds the recipe itself, so two that
/// ever shared a name would only replace each other.
fn recipe_digest(recipe: &Recipe) -> Result<String, AppError>
{
    let text = serde_json::to_vec(recipe)
        .map_err(|err| return AppError::Tool(format!("serialize the edited archive's recipe: {err}")))?;
    let digest = sha256_bytes(&text);
    let hex = digest.rsplit(':').next().unwrap_or(&digest);
    return Ok(hex.chars().take(FINGERPRINT_PREFIX_BYTES).collect());
}

/// Whether the finished copy is there, made from this recipe, and still holds
/// the bytes it was made with. Anything unreadable is made again.
fn is_current(game_root: &Path, recipe: &Recipe, home: &Path, copy: &Path) -> bool
{
    let record = fs::read_to_string(home.join(RECORD_FILE))
        .ok()
        .and_then(|text| return serde_json::from_str::<CopyRecord>(&text).ok());
    return record.is_some_and(|record| {
        return record.recipe == *recipe
            && cached_content_hash(game_root, copy).is_ok_and(|sha256| return sha256 == record.sha256);
    });
}

/// Remove the profile's copies that no archive of this plan uses. A game still
/// running from one keeps it: its launch gave the file a second name.
fn remove_unused(folder: &Path, used: &[EditedCopy])
{
    let Ok(entries) = fs::read_dir(folder) else
    {
        return;
    };
    for entry in entries.flatten()
    {
        let home = entry.path();
        if used.iter().any(|copy| return copy.path.starts_with(&home))
        {
            continue;
        }
        if let Err(err) = fs::remove_dir_all(&home)
        {
            log_warn!("could not remove the unused edited archive {}: {err}", home.display());
        }
    }
}

fn file_stamp(path: &Path) -> Option<(u64, SystemTime)>
{
    let metadata = fs::metadata(path).ok()?;
    return Some((metadata.len(), metadata.modified().ok()?));
}
