//! GXT text keys defined by more than one `.fxt` file in the CLEO text folder.

use crate::{CleoLayout, collect_text_key_conflicts};

/// Detect GXT text keys defined by more than one `.fxt` file.
/// Because duplicate keys resolve last-loaded-wins, two mods defining the same
/// key is a real (file-name-invisible) conflict.
pub(super) fn print_text_key_conflicts(layout: Option<&CleoLayout>)
{
    let conflicts = collect_text_key_conflicts(layout);
    if conflicts.is_empty()
    {
        return;
    }
    inventory_println!(
        "CLEO text key conflicts: {} key(s) defined in more than one .fxt (last loaded wins):",
        conflicts.len()
    );
    for conflict in &conflicts
    {
        inventory_println!("  {}: {}", conflict.key, conflict.files.join(", "));
    }
}
