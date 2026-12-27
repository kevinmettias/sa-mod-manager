//! Which source files an export packages: the game package's content extensions by default, plus extensions or names the request adds.

use super::{Path, OsStr};

/// Whether `file` is content the package's default extension list or the
/// request's explicit includes packs into the scaffold. Readmes, URLs and
/// images are not archive content unless explicitly included; `--all-files`
/// overrides this.
pub(super) fn is_packaged_content(
    file: &Path,
    includes: &[String],
    default_extensions: &[String],
) -> bool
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
    if default_extensions
        .iter()
        .any(|known| known.eq_ignore_ascii_case(extension.as_str()))
    {
        return true;
    }
    return includes.iter().any(|include| {
        let token = include.trim().trim_start_matches('.').to_ascii_lowercase();
        !token.is_empty() && (token == extension || token == name)
    });
}
