//! The preflight gate item: whether the profile's preflight passes, with its blockers as evidence.

use crate::prelude::{
    ForceMode, Path,
};
use crate::workspace::preflight_profile;
use super::{GateItem, GateStatus, capped_evidence, EVIDENCE_LIMIT};

pub(super) fn collect_preflight_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let Ok(preflight) = preflight_profile(game_root, profile_name, ForceMode::Unforced) else
    {
        items.push(GateItem {
            id: "preflight".to_string(),
            title: "The check before a start passes".to_string(),
            status: GateStatus::Unknown,
            detail: "preflight could not be evaluated".to_string(),
            evidence: Vec::new(),
        });
        return;
    };
    items.push(GateItem {
        id: "preflight".to_string(),
        title: "The check before a start passes".to_string(),
        status: if preflight.is_blocked()
        {
            GateStatus::Blocked
        }
        else
        {
            GateStatus::Ok
        },
        detail: format!(
            "{} blocker(s), {} warning(s)",
            preflight.blockers.len(),
            preflight.warnings.len()
        ),
        evidence: capped_evidence(
            preflight.blockers,
            EVIDENCE_LIMIT,
            "blocker(s); run `preflight` for the full list",
        ),
    });
}
