//! Findings from modloader.log: the summary is read here and classified by the
//! extracted game-doctor crate.

use super::{Path, Finding, read_modloader_log, Severity};

/// Whether a ModLoader log line came from the error channel.
#[derive(Clone, Copy)]
pub(super) enum LogLineRole
{
    Error,
    Warning,
}

/// Classification of one ModLoader log line in the manager's severity terms.
pub(super) struct LogClassification
{
    pub(super) severity: Severity,
    pub(super) suppressed: bool,
    pub(super) title: &'static str,
}

pub(super) fn collect_modloader_log_findings(game_root: &Path, findings: &mut Vec<Finding>)
{
    let Some(summary) = read_modloader_log(game_root) else
    {
        return;
    };
    findings.extend(super::map_game_doctor_findings(
        sa_mod_manager_game_doctors::collect_modloader_log_findings(&summary),
    ));
}

pub(super) fn classify_log_line(line: &str, role: LogLineRole) -> LogClassification
{
    let crate_role = match role
    {
        LogLineRole::Error => sa_mod_manager_game_doctors::LogLineRole::Error,
        LogLineRole::Warning => sa_mod_manager_game_doctors::LogLineRole::Warning,
    };
    let classification =
        sa_mod_manager_game_doctors::classify_log_line(line, crate_role);
    let severity = match classification.severity
    {
        sa_mod_manager_game_doctors::Severity::Info => Severity::Info,
        sa_mod_manager_game_doctors::Severity::Warning => Severity::Warning,
        sa_mod_manager_game_doctors::Severity::Error => Severity::Error,
    };
    return LogClassification {
        severity,
        suppressed: classification.suppressed,
        title: classification.title,
    };
}
