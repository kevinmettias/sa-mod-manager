//! Script load failures and errors CLEO recorded in `cleo.log`.

use sa_mod_manager_cleo_diagnostics::parse_cleo_log;
use super::{Path, fs, cleo_layout};

/// Log samples and file signatures read by this part.
pub(in crate::workspace::game) const ERROR_SAMPLE_LIMIT: usize = 10;

/// Surface script load failures and errors CLEO recorded in its
/// package-declared runtime log.
pub(in crate::workspace::game) fn print_cleo_log_diagnostics(game_root: &Path)
{
    let Some(path) = cleo_layout(game_root).and_then(|layout| layout.log) else {
        return;
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return;
    };
    let label = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("runtime log");
    let summary = parse_cleo_log(&text);
    if summary.is_clean()
    {
        println!(
            "{label:<16}: {} lines, no script load failures",
            summary.total_lines
        );
        return;
    }
    println!("{label:<16}: {} lines", summary.total_lines);
    if !summary.failed_scripts.is_empty()
    {
        println!(
            "  {} script(s) FAILED to load:",
            summary.failed_scripts.len()
        );
        for name in &summary.failed_scripts
        {
            println!("    {name}");
        }
    }
    if !summary.errors.is_empty()
    {
        let shown = summary.errors.len().min(ERROR_SAMPLE_LIMIT);
        println!(
            "  {} error line(s) (showing {shown}):",
            summary.errors.len()
        );
        for line in summary.errors.iter().take(shown)
        {
            println!("    {line}");
        }
    }
}
