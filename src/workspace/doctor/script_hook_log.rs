//! Package-resolved runtime log names for the extracted game doctor crate.

use super::Path;

/// Runtime log names for a doctor check from the loaded package's diagnostics
/// data.
pub(super) fn runtime_log_names(game_root: &Path) -> Vec<String>
{
    let context = crate::game::GameContext::resolve(game_root);
    return context
        .runtime_logs()
        .unwrap_or_default()
        .into_iter()
        .map(|log| log.path)
        .collect();
}
