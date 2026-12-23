//! Script load failures and errors CLEO recorded in its runtime log.

use crate::CleoLayout;
use sa_mod_manager_cleo_diagnostics::parse_cleo_log;
use sa_mod_manager_file_system::sandbox_fs as fs;

/// Log samples and file signatures read by this part.
pub(super) const ERROR_SAMPLE_LIMIT: usize = 10;

/// Surface script load failures and errors CLEO recorded in its
/// package-declared runtime log.
pub(super) fn print_cleo_log_diagnostics(layout: Option<&CleoLayout>)
{
    let Some(path) = layout.and_then(|layout| layout.log.as_deref()) else
    {
        return;
    };
    let Ok(text) = fs::read_to_string(path) else
    {
        return;
    };
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("runtime log");
    let summary = parse_cleo_log(&text);
    if summary.is_clean()
    {
        inventory_println!(
            "{label:<16}: {} lines, no script load failures",
            summary.total_lines
        );
        return;
    }
    inventory_println!("{label:<16}: {} lines", summary.total_lines);
    if !summary.failed_scripts.is_empty()
    {
        inventory_println!(
            "  {} script(s) FAILED to load:",
            summary.failed_scripts.len()
        );
        for name in &summary.failed_scripts
        {
            inventory_println!("    {name}");
        }
    }
    if !summary.errors.is_empty()
    {
        let shown = summary.errors.len().min(ERROR_SAMPLE_LIMIT);
        inventory_println!(
            "  {} error line(s) (showing {shown}):",
            summary.errors.len()
        );
        for line in summary.errors.iter().take(shown)
        {
            inventory_println!("    {line}");
        }
    }
}
