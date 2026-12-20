//! Package-driven CLEO health findings facade over the extracted CLEO runtime crate.

use super::{Path, PathBuf, cleo_runtime::cleo_layout};
#[cfg(feature = "cleo-runtime")]
pub(crate) use sa_mod_manager_cleo_runtime::{CleoDiagnostics, CleoScriptIssue, TextKeyConflict};

#[cfg(not(feature = "cleo-runtime"))]
mod unavailable
{
    #[derive(Clone)]
    pub(crate) struct TextKeyConflict
    {
        pub(crate) key: String,
        pub(crate) files: Vec<String>,
    }

    #[derive(Clone)]
    pub(crate) struct CleoScriptIssue
    {
        pub(crate) script: String,
        pub(crate) missing_plugins: Vec<String>,
        pub(crate) capabilities: Vec<String>,
    }

    #[derive(Clone, Default)]
    pub(crate) struct CleoDiagnostics
    {
        pub(crate) blacklisted_plugins: Vec<String>,
        pub(crate) fxt_conflicts: Vec<TextKeyConflict>,
        pub(crate) script_issues: Vec<CleoScriptIssue>,
    }

    impl CleoDiagnostics
    {
        pub(crate) fn is_empty(&self) -> bool
        {
            return self.blacklisted_plugins.is_empty()
                && self.fxt_conflicts.is_empty()
                && self.script_issues.is_empty();
        }
    }
}

#[cfg(not(feature = "cleo-runtime"))]
pub(crate) use self::unavailable::{CleoDiagnostics, CleoScriptIssue, TextKeyConflict};

/// Gather the CLEO diagnostics for an installed game folder: blacklisted
/// plugins, FXT text-key conflicts, and per-script missing-plugin issues.
pub(crate) fn collect_cleo_diagnostics(game_root: &Path) -> CleoDiagnostics
{
    let layout = cleo_layout(game_root);
    #[cfg(feature = "cleo-runtime")]
    {
        return sa_mod_manager_cleo_runtime::collect_cleo_diagnostics(layout.as_ref());
    }
    #[cfg(not(feature = "cleo-runtime"))]
    {
        let _ = layout;
        return CleoDiagnostics::default();
    }
}

/// The installed `.cleo` plugins CLEO5 blacklists.
pub(super) fn blacklisted_plugin_paths(game_root: &Path, cleo_plugins: &[PathBuf]) -> Vec<PathBuf>
{
    let layout = cleo_layout(game_root);
    #[cfg(feature = "cleo-runtime")]
    {
        return sa_mod_manager_cleo_runtime::blacklisted_plugin_paths(
            layout.as_ref(),
            cleo_plugins,
        );
    }
    #[cfg(not(feature = "cleo-runtime"))]
    {
        let _ = (layout, cleo_plugins);
        return Vec::new();
    }
}

/// GXT keys defined by more than one `.fxt` file in the package text folder.
pub(super) fn collect_text_key_conflicts(game_root: &Path) -> Vec<TextKeyConflict>
{
    let layout = cleo_layout(game_root);
    #[cfg(feature = "cleo-runtime")]
    {
        return sa_mod_manager_cleo_runtime::collect_text_key_conflicts(layout.as_ref());
    }
    #[cfg(not(feature = "cleo-runtime"))]
    {
        let _ = layout;
        return Vec::new();
    }
}
