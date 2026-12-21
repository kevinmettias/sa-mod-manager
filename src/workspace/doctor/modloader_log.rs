//! Findings from modloader.log: the summary is read here and classified by the
//! extracted game-doctor crate.

use super::{Path, Finding, read_modloader_log};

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
