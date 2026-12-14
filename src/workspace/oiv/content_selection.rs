//! Which source files an export packages: RPF content extensions by default, plus extensions or names the request adds.

use super::{Path, OsStr};

/// Content extensions packaged by default. Readmes, URLs and images are not
/// RPF payloads and only bloat the scaffold; `--all-files` overrides this.
pub(super) const DEFAULT_OIV_EXTENSIONS: [&str; 22] = [
    "asi", "dll", "wdr", "wdd", "wtd", "wft", "dff", "txd", "col", "ide", "ipl",
    "dat", "tbl", "xtbl", "gxt", "lua", "cs", "sco", "ini", "xml", "json", "wpl",
];

pub(super) fn is_oiv_file_content(file: &Path, includes: &[String]) -> bool
{
    let name = file
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let extension = file
        .extension()
        .and_then(OsStr::to_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    if DEFAULT_OIV_EXTENSIONS.contains(&extension.as_str())
    {
        return true;
    }
    return includes.iter().any(|include| {
        let token = include.trim().trim_start_matches('.').to_ascii_lowercase();
        !token.is_empty() && (token == extension || token == name)
    });
}
