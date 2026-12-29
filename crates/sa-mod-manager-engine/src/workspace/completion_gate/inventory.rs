//! The inventory and installation-requirements gate items: enabled packages awaiting review and the manual steps they carry.

use crate::prelude::{
    BTreeSet,
    read_mod_config_json,
};
use super::{GateItem, GateStatus, EVIDENCE_LIMIT, capped_evidence};

pub(super) fn collect_inventory_items(profile: &crate::prelude::ProfileJson, items: &mut Vec<GateItem>)
{
    let enabled: Vec<&crate::prelude::ProfileModEntry> = profile
        .mods
        .iter()
        .filter(|entry| entry.enabled)
        .collect();
    let disabled = profile.mods.len().saturating_sub(enabled.len());
    let mut review_pending = 0usize;
    let mut pending: Vec<(String, String, usize, usize)> = Vec::new();
    let mut manual_steps = 0usize;
    let mut manual: Vec<(usize, String, BTreeSet<String>)> = Vec::new();
    for entry in &enabled
    {
        let Ok(config) = read_mod_config_json(&entry.config) else
        {
            continue;
        };
        if config.review == Some(crate::model::ReviewState::NeedsReview)
        {
            review_pending = review_pending.saturating_add(1);
            pending.push((
                config.id.clone(),
                config.shape.map(|shape| shape.as_str().to_string()).unwrap_or_else(|| "package".to_string()),
                config.install_roots.len(),
                config.manual_payloads.len(),
            ));
        }
        manual_steps = manual_steps.saturating_add(config.manual_payloads.len());
        if !config.manual_payloads.is_empty()
        {
            let tools = config
                .manual_payloads
                .iter()
                .map(|payload| payload.tool.clone())
                .collect();
            manual.push((config.manual_payloads.len(), config.id.clone(), tools));
        }
    }
    pending.sort_by(|left, right| left.0.cmp(&right.0));
    manual.sort_by(|left, right| {
        return right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1));
    });
    items.push(GateItem {
        id: "inventory".to_string(),
        title: "Every mod was looked at".to_string(),
        status: if review_pending > 0
        {
            GateStatus::Attention
        }
        else
        {
            GateStatus::Ok
        },
        detail: format!(
            "{} enabled, {disabled} disabled; {review_pending} awaiting review",
            enabled.len()
        ),
        evidence: capped_evidence(
            pending
                .iter()
                .map(|(id, shape, roots, steps)| {
                    format!("awaiting review: {id} ({shape}, {roots} root(s), {steps} step(s))")
                })
                .collect(),
            EVIDENCE_LIMIT,
            "awaiting review",
        ),
    });
    items.push(GateItem {
        id: "requirements".to_string(),
        title: "What has to be done by hand is done".to_string(),
        status: if manual_steps > 0
        {
            GateStatus::Attention
        }
        else
        {
            GateStatus::Ok
        },
        detail: match manual_steps
        {
            0 => "No mod that is on asks for anything by hand".to_string(),
            1 => "1 step of a mod that is on is to be done by hand".to_string(),
            steps => format!("{steps} steps of mods that are on are to be done by hand"),
        },
        evidence: capped_evidence(
            manual
                .iter()
                .map(|(count, id, tools)| {
                    return format!(
                        "{id}: {count} step(s) ({})",
                        tools.iter().cloned().collect::<Vec<_>>().join(", ")
                    );
                })
                .collect(),
            EVIDENCE_LIMIT,
            "package(s) with manual steps; `mod info <id>` shows each package's steps",
        ),
    });
}
