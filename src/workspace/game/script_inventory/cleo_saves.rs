//! The `CLEO/cleo_saves/` runtime save data.

use super::{Path, list_matching, cleo_layout};

/// Inventory of the package-declared CLEO saves folder — runtime-generated
/// per-script save data, not mod content. Only printed when the folder exists.
pub(in crate::workspace::game) fn print_cleo_saves(game_root: &Path)
{
    let Some(dir) = cleo_layout(game_root).and_then(|layout| layout.saves) else
    {
        return;
    };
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
