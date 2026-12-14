//! Script load failures and errors CLEO recorded in `cleo.log`.

use crate::workspace::cleo_diagnostics::parse_cleo_log;
use super::{Path, fs};

/// Log samples and file signatures read by this part.
pub(in crate::workspace::game) const ERROR_SAMPLE_LIMIT: usize = 10;

/// Surface script load failures and errors CLEO recorded in `cleo.log`.
pub(in crate::workspace::game) fn print_cleo_log_diagnostics(game_root: &Path)
{
    let path = game_root.join("cleo.log");
    let Ok(text) = fs::read_to_string(&path) else {
        return;
    };
    let summary = parse_cleo_log(&text);
    if summary.is_clean()
    {
        println!(
            "cleo.log        : {} lines, no script load failures",
            summary.total_lines
        );
        return;
    }
    println!("cleo.log        : {} lines", summary.total_lines);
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
