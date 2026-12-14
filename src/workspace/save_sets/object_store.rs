//! The content-addressed object store every save set shares: locating objects and storing a manifest's files once.

use super::{log_warn, Path, PathBuf, save_sets_root, SaveRootManifest, AppError, is_manifest_path_safe, fs};

/// Shared content-addressed object store for every save set.
pub(crate) fn save_objects_root(game_root: &Path) -> PathBuf
{
    return save_sets_root(game_root).join("objects");
}

#[cfg(test)]
pub(super) fn save_object_path(game_root: &Path, sha256: &str) -> PathBuf
{
    return save_content_store(game_root).object_path(sha256);
}

pub(super) fn ensure_objects_from_manifest(
    game_root: &Path,
    manifest: &SaveRootManifest,
    source_root: &Path,
) -> Result<(), AppError>
{
    for file in &manifest.files
    {
        if !is_manifest_path_safe(&file.path)
        {
            return Err(AppError::Usage(format!(
                "unsafe save path in manifest: {}",
                file.path
            )));
        }
        ensure_save_object(game_root, &source_root.join(&file.path), &file.sha256)?;
    }
    return Ok(());
}

/// Store a file once by its SHA-256 (shared content-addressed store).
pub(super) fn ensure_save_object(
    game_root: &Path,
    source: &Path,
    sha256: &str,
) -> Result<(), AppError>
{
    let object = save_content_store(game_root).ensure(source, sha256)?;
    // Object GC spares an unreferenced object while it is fresh, because a
    // capture stores objects before its revision reaches the index. A reused
    // object kept its old time; mark it used now so GC running alongside the
    // capture cannot collect it.
    if let Err(err) = fs::File::options()
        .write(true)
        .open(&object)
        .and_then(|file| file.set_modified(std::time::SystemTime::now()))
    {
        log_warn!("could not mark save object {} as in use: {err}", object.display());
    }
    return Ok(());
}

pub(super) fn save_content_store(game_root: &Path) -> super::super::content_store::ContentStore
{
    return super::super::content_store::ContentStore::new(save_objects_root(game_root));
}
