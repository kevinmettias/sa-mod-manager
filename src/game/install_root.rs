//! The folder a game runs from, for a folder somebody typed or configured.

use crate::prelude::{Path, PathBuf, log_warn};

/// The game root of the install at `path`: the folder discovery reports, which
/// differs from `path` when the game sits below a wrapper (GTA IV Complete
/// Edition under Steam's `Grand Theft Auto IV/GTAIV`). A path that is not a
/// supported install is returned unchanged. Every user-supplied game root
/// (`--install`, `--game`, config, environment, detection) goes through this,
/// so placement, state and launch all use the folder the game actually runs
/// from.
pub(crate) fn install_root_for(path: &Path) -> PathBuf
{
    // Journals, run records and printed commands name game files by the game
    // root: a relative one (`--game .`) read from another working folder named
    // other files, so a run prepared with it could not be cleaned up elsewhere.
    let path = crate::reporting::absolute_path(without_stray_quote(path));
    let context = crate::game::GameContext::resolve(&path);
    if let Some(install) = context.install.as_ref()
    {
        return PathBuf::from(&install.root);
    }
    return path;
}

/// A folder typed on the Windows command line as `"F:\Games\GTA SA\"` arrives as
/// `F:\Games\GTA SA"`: the backslash before the closing quote escapes it, and
/// the still-open quote takes every later argument into the same one. No
/// Windows path holds a `"`, so the folder is the text before it; what was
/// swallowed after it is lost, and said so.
pub(super) fn without_stray_quote(path: &Path) -> PathBuf
{
    let Some(text) = path.to_str() else
    {
        return path.to_path_buf();
    };
    let Some((folder, rest)) = text.split_once('"') else
    {
        return path.to_path_buf();
    };
    let rest = rest.trim_matches(|character: char| character.is_whitespace() || character == '"');
    if !rest.is_empty()
    {
        log_warn!(
            "the folder `{folder}` ended in a backslash before its closing quote, which escapes it; \
             `{rest}` was read as part of it and ignored: drop the trailing backslash"
        );
    }
    return PathBuf::from(folder.trim_end());
}
