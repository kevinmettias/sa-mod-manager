//! Findings from ScriptHook-style script-loader logs, shared by GTA IV and GTA V.

use super::{Path, Finding, collect_scripthook_log_summary, FindingDraft, Severity};

/// Report script-loader logs: presence is informational, error/exception lines
/// are warnings with the offending lines as evidence.
pub(super) fn collect_scripthook_log_findings(
    game_root: &Path,
    names: &[&str],
    id_prefix: &str,
    findings: &mut Vec<Finding>,
)
{
    let summary = collect_scripthook_log_summary(game_root, names);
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
