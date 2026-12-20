//! Package-driven CLEO health findings facade over the extracted CLEO runtime crate.

use super::{Path, PathBuf, cleo_runtime::cleo_layout};
pub(crate) use sa_mod_manager_cleo_runtime::{CleoDiagnostics, CleoScriptIssue, TextKeyConflict};

/// Gather the CLEO diagnostics for an installed game folder: blacklisted
/// plugins, FXT text-key conflicts, and per-script missing-plugin issues.
pub(crate) fn collect_cleo_diagnostics(game_root: &Path) -> CleoDiagnostics
{
    let layout = cleo_layout(game_root);
    return sa_mod_manager_cleo_runtime::collect_cleo_diagnostics(layout.as_ref(), game_root);
}

/// The installed `.cleo` plugins CLEO5 blacklists.
pub(super) fn blacklisted_plugin_paths(game_root: &Path, cleo_plugins: &[PathBuf]) -> Vec<PathBuf>
{
    let layout = cleo_layout(game_root);
    return sa_mod_manager_cleo_runtime::blacklisted_plugin_paths(layout.as_ref(), cleo_plugins);
}

/// GXT keys defined by more than one `.fxt` file in the package text folder.
pub(super) fn collect_text_key_conflicts(game_root: &Path) -> Vec<TextKeyConflict>
{
    let layout = cleo_layout(game_root);
    return sa_mod_manager_cleo_runtime::collect_text_key_conflicts(layout.as_ref());
}
