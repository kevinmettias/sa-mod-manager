//! The mod-management-relevant settings in `CLEO/.cleo_config.ini`.

use crate::workspace::cleo_diagnostics::parse_cleo_config;
use super::{Path, fs};

/// Surface the mod-management-relevant settings from `CLEO/.cleo_config.ini`.
pub(in crate::workspace::game) fn print_cleo_config(game_root: &Path)
{
    let path = game_root.join("CLEO").join(".cleo_config.ini");
    let Ok(text) = fs::read_to_string(&path) else {
        return;
    };
    let config = parse_cleo_config(&text);
    println!("CLEO config ({} keys):", config.key_count);
    if config.highlights.is_empty()
    {
        println!("  (no notable settings)");
        return;
    }
    for highlight in &config.highlights
    {
        println!(
            "  {} = {}  ({})",
            highlight.key, highlight.value, highlight.note
        );
    }
}
