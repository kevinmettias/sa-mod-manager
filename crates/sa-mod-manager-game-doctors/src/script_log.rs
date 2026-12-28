//! Findings from ScriptHook-style script-loader logs, shared by GTA IV and GTA V.

use crate::finding::{Finding, FindingDraft, Severity};
use sa_mod_manager_script_logs::collect_script_log_summary;
use std::path::Path;

/// Report script-loader logs: presence is informational, error/exception lines
/// are warnings with the offending lines as evidence.
pub(crate) fn collect_scripthook_log_findings(
    game_root: &Path,
    names: &[String],
    id_prefix: &str,
    findings: &mut Vec<Finding>,
)
{
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let summary = collect_script_log_summary(game_root, &name_refs);
    for file in &summary.files
    {
        FindingDraft::new(
            "scripts",
            &format!(
                "{id_prefix}.log.{}",
                file.name.trim_end_matches(".log").to_ascii_lowercase()
            ),
            Severity::Info,
            &format!("{} present", file.name),
        )
        .fact(file.name.as_str(), format!("{} lines", file.lines))
        .detail(format!("{} line(s), {} bytes", file.lines, file.bytes))
        .push(findings);
    }
    if summary.error_lines > 0
    {
        FindingDraft::new(
            "scripts",
            &format!("{id_prefix}.log.errors"),
            Severity::Warning,
            &format!(
                "Script logs report {} error/exception line(s)",
                summary.error_lines
            ),
        )
        .detail(
            "A failing script usually crashes the game without an in-game message; the quoted \
             lines name the script to fix or remove.",
        )
        .evidence(summary.evidence)
        .fix("Fix or remove the named script under scripts/, then relaunch.")
        .push(findings);
    }
}
