//! `scan`: inventory the archives and folders under the mod roots.

use crate::prelude::{AppError, PathBuf, scan_roots};
use super::usage_error;

pub(super) fn handle_scan_command(arguments: Vec<String>) -> Result<(), AppError>
{
    let roots: Vec<PathBuf> = if arguments.is_empty() {
        default_mod_roots()
    } else {
        arguments.into_iter().map(PathBuf::from).collect()
    };
    if roots.is_empty()
    {
        return Err(usage_error(
            "no mod roots to scan; pass one or more folders, or set `mod_roots` in the config (config-init)",
        ));
    }
    return scan_roots(&roots);
}

pub(super) fn default_mod_roots() -> Vec<PathBuf>
{
    return crate::settings::default_mod_roots();
}
