//! The per-profile companion files (separators and `ModLoader` priorities) that follow a profile through copy, rename and delete.

use super::{Path, AppError, fs, ErrorContext, copy_file_atomic, PathBuf, state_directory};

/// A profile has two companion files (priority and separator state); added
/// entries are spaced 100 priorities apart.
pub(super) const COMPANION_COUNT: usize = 2;

/// Give `dest` the companion files of `source`, replacing any it had.
pub(super) fn copy_profile_companions(game_root: &Path, source: &str, dest: &str) -> Result<(), AppError>
{
    retire_profile_companions(game_root, dest)?;
    let source_files = profile_companion_files(game_root, source);
    let dest_files = profile_companion_files(game_root, dest);
    for (from, to) in source_files.into_iter().zip(dest_files)
    {
        if !from.is_file()
        {
            continue;
        }
        if let Some(parent) = to.parent()
        {
            fs::create_dir_all(parent)?;
        }
        copy_file_atomic(&from, &to)
            .with_context(|| format!("copy {} to {}", from.display(), to.display()))?;
    }
    return Ok(());
}

/// Per-profile files kept beside the profile json and keyed by its name: its
/// separators and its ModLoader priority overrides. A copy, rename or delete
/// of the profile carries them with it.
pub(super) fn profile_companion_files(game_root: &Path, profile: &str) -> [PathBuf; COMPANION_COUNT]
{
    let state = state_directory(game_root);
    return [
        super::super::separators::separators_path(&state, profile),
        super::super::modloader_priority::overrides_path(&state, profile),
    ];
}

/// Move a profile's companion files to the trash, recoverable with the
/// profile json the caller trashes beside them.
pub(super) fn retire_profile_companions(game_root: &Path, profile: &str) -> Result<(), AppError>
{
    let present: Vec<PathBuf> = profile_companion_files(game_root, profile)
        .into_iter()
        .filter(|path| path.is_file())
        .collect();
    crate::workspace::trash::move_paths_to_trash(game_root, "profiles", &present)?;
    return Ok(());
}
