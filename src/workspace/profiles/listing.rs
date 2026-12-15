//! Listing the loadable profiles of a game folder, with the active one marked.

use super::{Path, AppError, state_directory, read_active_profile, PathBuf, fs, has_extension_equal_to, OsStr};

pub(crate) fn list_profiles(game_root: &Path) -> Result<(), AppError>
{
    let profiles = state_directory(game_root).join("profiles");
    if !profiles.exists()
    {
        println!("no profiles found; run `init` first");
        return Ok(());
    }

    let (found, legacy) = profile_files(&profiles)?;
    print_profile_files(found, &read_active_profile(game_root));
    if legacy > 0
    {
        println!(
            "ignored {legacy} legacy .profile file(s); only .json profiles are listed and loadable"
        );
    }
    return Ok(());
}

/// The loadable profiles plus the count of obsolete `.profile` files. The
/// legacy header-only format is not read by any command, so listing it beside a
/// modern profile would present two names for one thing (and unloadable names).
pub(super) fn profile_files(profiles: &Path) -> Result<(Vec<PathBuf>, usize), AppError>
{
    let mut found = Vec::new();
    let mut legacy = 0usize;
    for entry in fs::read_dir(profiles)?
    {
        let entry = entry?;
        let path = entry.path();
        if has_extension_equal_to(&path, "json")
        {
            found.push(path);
        }
        else if has_extension_equal_to(&path, "profile")
        {
            legacy = legacy.saturating_add(1);
        }
    }
    found.sort();
    return Ok((found, legacy));
}

pub(super) fn print_profile_files(found: Vec<PathBuf>, active: &str)
{
    if found.is_empty()
    {
        println!("no profiles found");
    }
    else
    {
        for profile in found
        {
            let name = profile
                .file_stem()
                .and_then(OsStr::to_str)
                .unwrap_or("unknown");
            let marker = if name == active { " (active)" } else { "" };
            println!("{name}{marker}");
        }
    }
}
