//! Root manifests: scanning a save root, copying the files a manifest names, comparing manifests, and leaving the player's media out.

use super::{Path, SaveRootManifest, AppError, collect_files_recursive, normalize_path, ErrorContext, fs, sha256_file, SaveFileManifest, SaveRootSource, copy_file_atomic, BTreeMap, UNIX_EPOCH, SaveRecency, effective_mtimes};

/// Folders a save root can hold that are the player's media, not game state:
/// GTA San Andreas keeps the radio's own tracks and the camera's photos in
/// its user-files folder beside the saves and settings, and GTA V keeps the
/// Rockstar Editor's clips in `videos`.
pub(super) const PLAYER_MEDIA_FOLDERS: [&str; 3] = ["User Tracks", "Gallery", "videos"];

/// Files a cloud-save client keeps beside the saves to record what it last
/// synced: the Rockstar Games Launcher's `cloudsavedata.dat` in each GTA IV
/// and GTA V profile folder, and Steam Auto-Cloud's `steam_autocloud.vdf`.
/// The client owns them and rewrites them while it runs.
pub(super) const CLOUD_SYNC_FILES: [&str; 2] = ["cloudsavedata.dat", "steam_autocloud.vdf"];

/// Whether a root-relative path lies in a player media folder.
pub(crate) fn is_player_media_path(path: &str) -> bool
{
    let Some((folder, _)) = path.split_once('/') else {
        return false;
    };
    return PLAYER_MEDIA_FOLDERS.iter().any(|media| media.eq_ignore_ascii_case(folder));
}

/// Whether a root-relative path is a cloud-save client's own record.
pub(crate) fn is_cloud_sync_path(path: &str) -> bool
{
    let name = path.rsplit('/').next().unwrap_or(path);
    return CLOUD_SYNC_FILES.iter().any(|file| file.eq_ignore_ascii_case(name));
}

/// Whether a save set leaves a root-relative path alone: the player's media,
/// or a cloud-save client's record. They stay in place through a session and
/// are neither captured, compared nor replaced, so a new song, photo or clip
/// is not a save change and is not copied into the vault. A session that put
/// back an older `cloudsavedata.dat` under the running Rockstar launcher left
/// its record of the last sync wrong, and it reported every save as a
/// conflict with the cloud.
pub(crate) fn is_unowned_save_path(path: &str) -> bool
{
    return is_player_media_path(path) || is_cloud_sync_path(path);
}

/// Build a manifest of every file under `root` but the player's media.
/// Missing roots yield an empty manifest so a set can still be created before
/// the game has written saves. Equally dated saves are ordered as the game at
/// `game_root` played them.
pub(crate) fn manifest_for_root(
    game_root: &Path,
    root: &Path,
    label: &str,
) -> Result<SaveRootManifest, AppError>
{
    return build_root_manifest(&SaveRecency::for_game(game_root), root, label);
}

fn build_root_manifest(
    recency: &SaveRecency,
    root: &Path,
    label: &str,
) -> Result<SaveRootManifest, AppError>
{
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    if root.is_dir()
    {
        for file in collect_files_recursive(root)?
        {
            let Ok(relative) = file.strip_prefix(root) else {
                continue;
            };
            let path = normalize_path(&relative.to_string_lossy());
            if path.is_empty() || is_unowned_save_path(&path)
            {
                continue;
            }
            let metadata = fs::metadata(&file)
                .with_context(|| format!("read metadata {}", file.display()))?;
            let bytes = metadata.len();
            let mtime_unix_nanos = metadata
                .modified()
                .ok()
                .and_then(|modified| modified.duration_since(UNIX_EPOCH).ok())
                .map(|duration| u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX));
            let sha256 = sha256_file(&file)?;
            total_bytes = total_bytes.saturating_add(bytes);
            files.push(SaveFileManifest {
                path,
                sha256,
                bytes,
                mtime_unix_nanos,
            });
        }
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    let references: Vec<&SaveFileManifest> = files.iter().collect();
    let source_for = |file: &SaveFileManifest| return Some(root.join(&file.path));
    let times = effective_mtimes(recency, &references, |_| None, source_for, None);
    for file in &mut files
    {
        if let Some(time) = times.get(&file.path)
        {
            file.mtime_unix_nanos = Some(*time);
        }
    }
    return Ok(SaveRootManifest {
        label: label.to_string(),
        files,
        total_bytes,
    });
}

/// `manifest_for_root` for every save root of the game at `game_root`.
pub(crate) fn manifest_for_roots(
    game_root: &Path,
    roots: &[SaveRootSource<'_>],
) -> Result<Vec<SaveRootManifest>, AppError>
{
    let recency = SaveRecency::for_game(game_root);
    let mut manifests = Vec::new();
    for root in roots
    {
        manifests.push(build_root_manifest(&recency, root.path, root.label)?);
    }
    return Ok(manifests);
}

/// Copy the files a manifest names from `root` into `target`. Used for capture
/// and session snapshots; never writes to `root`.
pub(crate) fn copy_manifest_files(
    root: &Path,
    manifest: &SaveRootManifest,
    target: &Path,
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
        let source = root.join(&file.path);
        let destination = target.join(&file.path);
        if let Some(parent) = destination.parent()
        {
            fs::create_dir_all(parent)?;
        }
        copy_file_atomic(&source, &destination)?;
    }
    return Ok(());
}

pub(super) fn is_manifest_path_safe(path: &str) -> bool
{
    return crate::reporting::is_contained_relative_path(path);
}

/// Whether two manifest lists hold the same save files with the same content.
/// Modification times are metadata (and a cloud-save client can rewrite them
/// without changing a byte), so an idempotent capture compares content only.
pub(crate) fn manifests_content_equal(left: &[SaveRootManifest], right: &[SaveRootManifest]) -> bool
{
    if left.len() != right.len()
    {
        return false;
    }
    return left.iter().zip(right.iter()).all(|(expected, actual)| {
        return expected.label == actual.label
            && expected.files.len() == actual.files.len()
            && expected.files.iter().zip(actual.files.iter()).all(|(left_file, right_file)| {
                return left_file.path == right_file.path
                    && left_file.sha256 == right_file.sha256
                    && left_file.bytes == right_file.bytes;
            });
    });
}

/// Human-readable differences between the expected and current manifests.
pub(crate) fn manifest_differences(
    expected: &[SaveRootManifest],
    actual: &[SaveRootManifest],
) -> Vec<String>
{
    let mut differences = Vec::new();
    for (index, expected_root) in expected.iter().enumerate()
    {
        let Some(actual_root) = actual.get(index) else {
            differences.push(format!(
                "root {} ({}) is missing",
                index, expected_root.label
            ));
            continue;
        };
        // A revision captured before the player's media were left out may
        // still list them; they are no save change either way.
        let expected_files: BTreeMap<&str, &str> = expected_root
            .files
            .iter()
            .filter(|file| !is_unowned_save_path(&file.path))
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect();
        let actual_files: BTreeMap<&str, &str> = actual_root
            .files
            .iter()
            .filter(|file| !is_unowned_save_path(&file.path))
            .map(|file| (file.path.as_str(), file.sha256.as_str()))
            .collect();
        for (path, expected_sha256) in &expected_files
        {
            match actual_files.get(path)
            {
                None => differences.push(format!(
                    "{}: removed outside the manager",
                    path
                )),
                Some(sha256) if sha256 != expected_sha256 => differences.push(format!(
                    "{}: changed outside the manager",
                    path
                )),
                _ => {}
            }
        }
        for path in actual_files.keys()
        {
            if !expected_files.contains_key(path)
            {
                differences.push(format!(
                    "{}: added outside the manager",
                    path
                ));
            }
        }
    }
    for (index, actual_root) in actual.iter().enumerate().skip(expected.len())
    {
        differences.push(format!(
            "root {} ({}) was not part of the set",
            index, actual_root.label
        ));
    }
    return differences;
}
