//! The `CLEO/cleo_saves/` runtime save data.

use super::{Path, list_matching};

/// Inventory of `CLEO/cleo_saves/` — runtime-generated per-script save data, not
/// mod content. Only printed when the folder exists.
pub(in crate::workspace::game) fn print_cleo_saves(game_root: &Path)
{
    let dir = game_root.join("CLEO").join("cleo_saves");
    if !dir.is_dir()
    {
        return;
    }
    let files = list_matching(&dir, |_| true).unwrap_or_default();
    println!(
        "CLEO saves     : {} (runtime user data, not mod content)",
        files.len()
    );
}
