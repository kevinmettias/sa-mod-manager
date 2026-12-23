//! Findings from modloader.log: the summary is read here and classified by the
//! extracted game-doctor crate.

use super::{Path, Finding, read_modloader_log};

pub(super) fn collect_modloader_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(summary) = read_modloader_log(game_root) else
    {
        return;
    };
    findings.extend(super::doctor_findings(
        "modloader_log", // domain-vocabulary: allow: game-doctors plugin action id
        Path::new("."),
        serde_json::json!({
            "version": summary.version,
            "errors": summary.errors,
            "warnings": summary.warnings,
            "truncated": summary.truncated,
        }),
    ));
}
