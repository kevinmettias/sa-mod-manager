//! Paths a mod, a package or a profile names, read as places below a folder and never outside it.

use crate::app_error::AppError;
use crate::names::normalize_path;
use std::path::PathBuf;

/// Names Windows treats as devices, never files.
const WINDOWS_RESERVED_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6",
    "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7",
    "LPT8", "LPT9",
];

pub fn path_from_package_root(source_root: &str) -> Result<PathBuf, AppError>
{
    let normalized = normalize_path(source_root);
    if normalized == "."
    {
        return Ok(PathBuf::new());
    }
    let mut out = PathBuf::new();
    for part in normalized.split('/')
    {
        if part.is_empty() || part == "."
        {
            continue;
        }
        if part == ".." || part.contains(':')
        {
            return Err(AppError::Usage(format!(
                "unsafe source root: {source_root}"
            )));
        }
        // A device name or a trailing dot or space is a name Windows reads
        // differently from how an extended-length path creates it: the game
        // cannot open such a folder, nor Explorer remove it.
        if let Some(hazard) = entry_name_hazard(part)
        {
            return Err(AppError::Usage(format!(
                "unsafe path {source_root}: {hazard}"
            )));
        }
        out.push(part);
    }
    return Ok(out);
}

/// Why a path is unsafe to materialize on Windows, if it is: an archive
/// entry, or a target a profile or patch names in the game folder.
pub fn entry_name_hazard(name: &str) -> Option<String>
{
    for component in name.replace('\\', "/").split('/')
    {
        if component.is_empty() || component == "."
        {
            continue;
        }
        if component.contains(':')
        {
            return Some(format!("`{component}` contains a colon (alternate data stream)"));
        }
        if component.ends_with(' ') || component.ends_with('.')
        {
            return Some(format!("`{component}` ends with a space or dot"));
        }
        let stem = component
            .split('.')
            .next()
            .unwrap_or("")
            .trim_end_matches([' ', '.'])
            .to_ascii_uppercase();
        if WINDOWS_RESERVED_NAMES.contains(&stem.as_str())
        {
            return Some(format!("`{component}` uses reserved device name {stem}"));
        }
    }
    return None;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_game_path_naming_a_device_or_ending_in_a_dot_is_refused()
    {
        // A root or patch target is checked with this rule when it is set
        // and again when a run deploys it. It refused only `..` and drives:
        // `AUX` or `plugins.` were accepted, and the run created a folder
        // Windows names a device, or strips the dot from, which the game
        // cannot open and Explorer cannot delete. An archive entry with such
        // a name was already refused.
        for unsafe_path in a_game_path_naming_a_device_or_ending_in_a_dot_is_refused_cases()
        {
            assert!(path_from_package_root(unsafe_path).is_err(), "{unsafe_path} is refused");
        }
        for safe_path in a_game_path_naming_a_device_or_ending_in_a_dot_is_refused_cases_2()
        {
            assert!(path_from_package_root(safe_path).is_ok(), "{safe_path} is accepted");
        }
    }


    /// Cases for `a_game_path_naming_a_device_or_ending_in_a_dot_is_refused`, declared apart from the logic that reads them.
    fn a_game_path_naming_a_device_or_ending_in_a_dot_is_refused_cases() -> Vec<&'static str>
    {
        return vec!["AUX", "modloader/aux.ini", "COM1/x.asi", "plugins.", "my mod /x.asi"];
    }

    /// Cases for `a_game_path_naming_a_device_or_ending_in_a_dot_is_refused`, declared apart from the logic that reads them.
    fn a_game_path_naming_a_device_or_ending_in_a_dot_is_refused_cases_2() -> Vec<&'static str>
    {
        return vec![".", "modloader/aux_data/x.asi", "data/handling.cfg", "./cleo"];
    }
}
