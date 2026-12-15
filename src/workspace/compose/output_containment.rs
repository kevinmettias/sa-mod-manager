//! Keeping compose's writes contained: refuse an output folder over the game, the manager state or a source mod, and a target that escapes the package root.

use crate::planning::IndexedMod;
use crate::prelude::{
    AppError,
    state_directory,
};
use std::path::{Component, Path, PathBuf};

/// Refuse an output folder whose game-relative copies would land on the
/// game's own files (the output is the game root), in the manager's state, or
/// inside a source mod the composition reads, which compose never edits.
/// Paths are compared as the file system resolves them, so another spelling
/// of the same folder (`game/data/..`, another case on Windows, a link) is
/// the same folder. A folder of its own inside the game folder is allowed.
pub(super) fn ensure_separate_compose_output(
    game_root: &Path,
    output: &Path,
    mods: &[IndexedMod],
) -> Result<(), AppError>
{
    let resolved = resolved_location(output);
    let refusal = |what: String| {
        return Err(AppError::Usage(format!(
            "compose output {} is {what}; choose a folder outside it",
            output.display()
        )));
    };
    if resolved == resolved_location(game_root)
    {
        return refusal("the game root itself".to_string());
    }
    if resolved.starts_with(resolved_location(&state_directory(game_root)))
    {
        return refusal("inside the manager state".to_string());
    }
    for indexed_mod in mods
    {
        if resolved.starts_with(resolved_location(&indexed_mod.source_root))
        {
            return refusal(format!("inside the source of mod {}", indexed_mod.id));
        }
    }
    return Ok(());
}

/// Where a path leads once the file system resolves it: absolute, the part
/// that exists in its stored spelling (links followed, case as on disk), and
/// the part still to be created appended with `.` and `..` applied.
pub(super) fn resolved_location(path: &Path) -> PathBuf
{
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let components: Vec<Component<'_>> = absolute.components().collect();
    for existing in (1..=components.len()).rev()
    {
        let Some((present, missing)) = components.split_at_checked(existing) else {
            continue;
        };
        let Ok(mut resolved) = present.iter().collect::<PathBuf>().canonicalize() else {
            continue;
        };
        for component in missing
        {
            match component
            {
                Component::ParentDir =>
                {
                    resolved.pop();
                }
                Component::CurDir => {}
                other => resolved.push(other),
            }
        }
        return resolved;
    }
    return absolute;
}

/// A compose target as a relative path under the output package; absolute
/// paths and `..` segments are refused so a target can never escape it.
pub(crate) fn relative_target_path(target: &str) -> Result<PathBuf, AppError>
{
    let mut path = PathBuf::new();
    for part in target.replace('\\', "/").split('/')
    {
        if part.is_empty() || part == "."
        {
            continue;
        }
        if part == ".."
        {
            return Err(AppError::Usage(format!(
                "compose target `{target}` escapes the package root"
            )));
        }
        path.push(part);
    }
    if path.as_os_str().is_empty()
    {
        return Err(AppError::Usage(format!(
            "compose target `{target}` names no file"
        )));
    }
    return Ok(path);
}
