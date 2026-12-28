//! The files a snapshot of a target would hold, with their sizes and hashes.

use super::{PathBuf, StateBackupTarget, AppError, state_directory, global_paths, sha256_file, fs, Path, is_blocked_file, is_blocked_directory, StateBackupFile};

pub(super) struct PlannedFile
{
    pub(super) scope: String,
    pub(super) path: String,
    pub(super) source: PathBuf,
    pub(super) sha256: String,
    pub(super) size: u64,
    /// When it was last written, as read before its bytes were.
    pub(super) modified: Option<std::time::SystemTime>,
}

impl PlannedFile
{
    /// The manifest entry for this file as the walk found it.
    pub(super) fn as_backup_file(&self) -> StateBackupFile
    {
        return StateBackupFile {
            scope: self.scope.clone(),
            path: self.path.clone(),
            sha256: self.sha256.clone(),
            size: self.size,
        };
    }

    /// Whether the file is still the one that was hashed: nothing wrote it since.
    pub(super) fn is_as_planned(&self) -> bool
    {
        let Ok(metadata) = fs::symlink_metadata(&self.source) else
        {
            return false;
        };
        return self.modified.is_some() && metadata.modified().ok() == self.modified && metadata.len() == self.size;
    }
}

pub(super) fn plan_files(target: StateBackupTarget<'_>) -> Result<Vec<PlannedFile>, AppError>
{
    let mut files = Vec::new();
    match target
    {
        StateBackupTarget::Game(game_root) =>
        {
            let state = state_directory(game_root);
            if state.is_dir()
            {
                collect_state_files(game_root, &state, &mut files)?;
            }
        }
        StateBackupTarget::Global =>
        {
            for (name, path) in global_paths()
            {
                if path.is_file()
                {
                    let metadata = fs::metadata(&path)?;
                    let hash = sha256_file(&path)?;
                    files.push(PlannedFile {
                        scope: "global".to_string(),
                        path: name,
                        size: metadata.len(),
                        modified: metadata.modified().ok(),
                        source: path,
                        sha256: hash,
                    });
                }
            }
        }
    }
    return Ok(files);
}

pub(super) fn collect_state_files(
    game_root: &Path,
    state: &Path,
    files: &mut Vec<PlannedFile>,
) -> Result<(), AppError>
{
    let mut stack = vec![state.to_path_buf()];
    while let Some(directory) = stack.pop()
    {
        let entries = fs::read_dir(&directory)?;
        for entry in entries.filter_map(|entry| entry.ok())
        {
            let path = entry.path();
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.file_type().is_symlink()
            {
                continue;
            }
            if metadata.is_dir()
            {
                push_unblocked_directory(&mut stack, &path, state);
                continue;
            }
            if !metadata.is_file() || is_blocked_file(&path, state)
            {
                continue;
            }
            let relative = path
                .strip_prefix(game_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            files.push(PlannedFile {
                scope: "game".to_string(),
                path: relative,
                size: metadata.len(),
                modified: metadata.modified().ok(),
                source: path.clone(),
                sha256: sha256_file(&path)?,
            });
        }
    }
    return Ok(());
}

/// Queue a directory for the state walk unless a blocked subtree owns it.
pub(super) fn push_unblocked_directory(stack: &mut Vec<PathBuf>, path: &Path, state: &Path)
{
    if !is_blocked_directory(path, state)
    {
        stack.push(path.to_path_buf());
    }
}
