//! Findings from modloader.log, with each line classified by channel and known
//! benign noise.

use crate::finding::{Finding, FindingDraft, Severity};
use sa_mod_manager_modloader_ini::ModLoaderLogSummary;

/// How many ModLoader log findings one report lists.
pub const LOG_FINDING_LIMIT: usize = 25;

pub fn collect_modloader_log_findings(summary: &ModLoaderLogSummary) -> Vec<Finding>
{
    return collect_modloader_log_fields(
        summary.version.as_deref(),
        &summary.errors,
        &summary.warnings,
        summary.truncated,
    );
}

/// Same findings from the summary's fields, for callers that received the log
/// through a plugin response instead of the compiled summary type.
pub fn collect_modloader_log_fields(
    version: Option<&str>,
    errors: &[String],
    warnings: &[String],
    truncated: bool,
) -> Vec<Finding>
{
    let mut findings = Vec::new();
    if let Some(version) = version
    {
        FindingDraft::new(
            "modloader",
            "modloader.version",
            Severity::Info,
            &format!("ModLoader version: {version}"),
        )
        .fact("ModLoader", version)
        .detail("Read from the current modloader.log banner.")
        .push(&mut findings);
    }
    for line in errors
        .iter()
        .chain(warnings.iter())
        .take(LOG_FINDING_LIMIT)
    {
        let classification = classify_log_line(
            line,
            if errors.contains(line)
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
        .push(&mut findings);
    }
    if truncated
    {
        FindingDraft::new(
            "modloader",
            "modloader.log_truncated",
            Severity::Info,
            "ModLoader log has more warnings/errors than shown",
        )
        .detail("The doctor caps retained log lines; inspect modloader.log for the rest.")
        .push(&mut findings);
    }
    return findings;
}

pub struct LogClassification
{
    pub severity: Severity,
    pub suppressed: bool,
    pub title: &'static str,
}

/// Whether a ModLoader log line came from the error channel.
#[derive(Clone, Copy)]
pub enum LogLineRole
{
    Error,
    Warning,
}

impl LogLineRole
{
    fn is_error(self) -> bool
    {
        return matches!(self, LogLineRole::Error);
    }
}

pub fn classify_log_line(line: &str, role: LogLineRole) -> LogClassification
{
    let is_error = role.is_error();
    // A line a game's loader writes on every healthy run is that game's
    // package data (`expected_line` in its diagnostics.toml), set aside where
    // the log is read, so it never reaches this classification.
    let lower = line.to_ascii_lowercase();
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
