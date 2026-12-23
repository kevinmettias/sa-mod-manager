//! The mod-management-relevant settings in the CLEO config file.

use crate::CleoLayout;
use sa_mod_manager_cleo_diagnostics::parse_cleo_config;
use sa_mod_manager_file_system::sandbox_fs as fs;

/// Surface the mod-management-relevant settings from the package-declared CLEO
/// config file.
pub(super) fn print_cleo_config(layout: Option<&CleoLayout>)
{
    let Some(layout) = layout else
    {
        return;
    };
    let Some(path) = layout.config_file.as_deref() else
    {
        return;
    };
    let Ok(text) = fs::read_to_string(path) else
    {
        return;
    };
    let config = parse_cleo_config(&text, &layout.config_highlights);
    inventory_println!("CLEO config ({} keys):", config.key_count);
    if config.highlights.is_empty()
    {
        inventory_println!("  (no notable settings)");
        return;
    }
    for highlight in &config.highlights
    {
        inventory_println!(
            "  {} = {}  ({})",
            highlight.key, highlight.value, highlight.note
        );
    }
}
