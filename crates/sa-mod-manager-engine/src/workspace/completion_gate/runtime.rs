//! The runtime gate item: the bootstrap plan's runtime files, present, differing or missing.

use crate::prelude::{
    Path, collect_bootstrap_plan,
};
use super::{GateItem, GateStatus, capped_evidence, EVIDENCE_LIMIT};

pub(super) fn collect_runtime_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let Ok(plan) = collect_bootstrap_plan(game_root, profile_name) else
    {
        items.push(GateItem {
            id: "runtime".to_string(),
            title: "The loaders are in the game folder".to_string(),
            status: GateStatus::Unknown,
            detail: "the bootstrap plan could not be evaluated".to_string(),
            evidence: Vec::new(),
        });
        return;
    };
    let differing = plan
        .files
        .iter()
        .filter(|file| file.exists && !file.identical)
        .count();
    items.push(GateItem {
        id: "runtime".to_string(),
        title: "The loaders are in the game folder".to_string(),
        status: if plan.missing > 0
        {
            GateStatus::Attention
        }
        else
        {
            GateStatus::Ok
        },
        detail: format!(
            "{} runtime file(s): {} present ({} identical, {differing} differing), {} missing",
            plan.files.len(),
            plan.present,
            plan.identical,
            plan.missing
        ),
        evidence: capped_evidence(
            plan.files
                .iter()
                .filter(|file| !file.exists)
                .map(|file| {
                    if file.installable
                    {
                        return format!(
                            "missing: {} ({}) — install with `bootstrap-install {}`",
                            file.destination, file.mod_id, file.mod_id
                        );
                    }
                    return format!("missing: {} ({})", file.destination, file.mod_id);
                })
                .collect(),
            EVIDENCE_LIMIT,
            "missing file(s); run `bootstrap-plan` for the full list",
        ),
    });
}
