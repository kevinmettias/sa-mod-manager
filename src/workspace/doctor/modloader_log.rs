//! Findings from modloader.log, with each line classified by channel and known benign noise.

use super::{Path, Finding, read_modloader_log, FindingDraft, Severity};

/// How many ModLoader log findings one report lists.
pub(super) const LOG_FINDING_LIMIT: usize = 25;

pub(super) fn collect_modloader_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(summary) = read_modloader_log(game_root) else {
        return;
    };
    if let Some(version) = &summary.version
    {
        FindingDraft::new(
            "modloader",
            "modloader.version",
            Severity::Info,
            &format!("ModLoader version: {version}"),
        )
        .detail("Read from the current modloader.log banner.")
        .push(findings);
    }
    for line in summary
        .errors
        .iter()
        .chain(summary.warnings.iter())
        .take(LOG_FINDING_LIMIT)
    {
        let classification = classify_log_line(
            line,
            if summary.errors.contains(line)
            {
                LogLineRole::Error
            }
            else
            {
                LogLineRole::Warning
            },
        );
        FindingDraft::new(
            "modloader",
            "modloader.log",
            classification.severity,
            classification.title,
        )
        .detail(line.clone())
        .suppressed(classification.suppressed)
        .push(findings);
    }
    if summary.truncated
    {
        FindingDraft::new(
            "modloader",
            "modloader.log_truncated",
            Severity::Info,
            "ModLoader log has more warnings/errors than shown",
        )
        .detail("The doctor caps retained log lines; inspect modloader.log for the rest.")
        .push(findings);
    }
}

pub(super) struct LogClassification
{
    pub(super) severity: Severity,
    pub(super) suppressed: bool,
    pub(super) title: &'static str,
}

/// Whether a ModLoader log line came from the error channel.
#[derive(Clone, Copy)]
pub(super) enum LogLineRole
{
    Error,
    Warning,
}

impl LogLineRole
{
    pub(super) fn is_error(self) -> bool
    {
        return matches!(self, LogLineRole::Error);
    }
}

pub(super) fn classify_log_line(line: &str, role: LogLineRole) -> LogClassification
{
    let is_error = role.is_error();
    let lower = line.to_ascii_lowercase();
    if lower.contains("gta3.std.dmaudio")
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader DMAudio plugin is for GTA III/Vice City",
        };
    }
    if lower.contains("no handler or callme for file")
        // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
        && [".wav", ".earshot", ".txt", ".ini", ".png", ".url"]
            .iter()
            .any(|extension| lower.contains(extension))
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader does not handle this asset type",
        };
    }
    if lower.contains("handler \"<none>\"")
    {
        return LogClassification {
            severity: Severity::Info,
            suppressed: true,
            title: "ModLoader found an asset with no handler",
        };
    }
    if lower.contains("simplelimitadjuster_imgfiles")
    {
        return LogClassification {
            severity: Severity::Warning,
            suppressed: false,
            title: "RoSA image-limit ASI failed to load",
        };
    }
    return LogClassification {
        severity: if is_error { Severity::Error } else { Severity::Warning },
        suppressed: false,
        title: if is_error {
            "ModLoader reported an error"
        } else {
            "ModLoader reported a warning"
        },
    };
}
