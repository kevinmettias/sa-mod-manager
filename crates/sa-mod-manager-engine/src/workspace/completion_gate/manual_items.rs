//! The gate items only the owner can validate, which the manager lists as manual.

use super::{GateItem, GateStatus};

pub(super) fn push_manual_items(items: &mut Vec<GateItem>)
{
    for (id, title, detail) in [
        (
            "sessions",
            "You played with it and it ran well",
            "only you can say that",
        ),
        (
            "fixtures",
            "The manager has tests for such a profile",
            "tracked in docs/plans/stress-test.md and the smoke suite",
        ),
        (
            "unsupported",
            "What the manager cannot do yet is written down",
            "tracked in the stress-test findings and expanded-scope plans",
        ),
    ]
    {
        items.push(GateItem {
            id: id.to_string(),
            title: title.to_string(),
            status: GateStatus::Manual,
            detail: detail.to_string(),
            evidence: Vec::new(),
        });
    }
}
