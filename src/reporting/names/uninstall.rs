//! Uninstall and revert artifacts recognized by whole-token path segments, never install payload.


/// A path that is an uninstall/revert artifact rather than install content.
/// Mod packages commonly pair an installer with an uninstaller, and an
/// `Uninstall/` folder holds the game's original files; installing those would
/// undo the mod, so they are reported as removal steps, never as payload.
pub(crate) fn is_uninstall_path(path: &str) -> bool
{
    return path
        .split(['/', '\\'])
        .filter(|segment| !segment.is_empty())
        .any(is_uninstall_name);
}

/// One path segment named as an uninstaller: whole tokens, so `Uninstall`,
/// `Uninstaller.oiv` and `Uninstall/popcycle.dat` match while a name that
/// merely contains the letters does not.
pub(super) fn is_uninstall_name(segment: &str) -> bool
{
    let lower = segment.to_ascii_lowercase();
    return lower
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|token| matches!(token, "uninstall" | "uninstaller"));
}
