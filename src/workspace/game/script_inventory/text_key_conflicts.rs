//! GXT text keys defined by more than one `.fxt` file in `cleo_text/`.

use super::{Path, collect_text_key_conflicts};

/// Detect GXT text keys defined by more than one `.fxt` file in `cleo_text/`.
/// Because duplicate keys resolve last-loaded-wins, two mods defining the same
/// key is a real (file-name-invisible) conflict.
pub(in crate::workspace::game) fn print_text_key_conflicts(game_root: &Path)
{
    let conflicts = collect_text_key_conflicts(game_root);
    if conflicts.is_empty()
    {
        return;
    }
    println!(
        "CLEO text key conflicts: {} key(s) defined in more than one .fxt (last loaded wins):",
        conflicts.len()
    );
    for conflict in &conflicts
    {
        println!("  {}: {}", conflict.key, conflict.files.join(", "));
    }
}
