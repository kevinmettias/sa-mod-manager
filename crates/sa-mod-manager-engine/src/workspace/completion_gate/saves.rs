//! The save protection gate item: the resolved save policy and whether snapshots have a save root to protect.

use crate::prelude::{
    Path, SavePolicyOverrides, resolve_save_policy,
};
use super::{GateStatus, GateItem};

pub(super) struct SavePolicyStatus
{
    pub(super) status: GateStatus,
    pub(super) note: &'static str,
}

/// The install and save-root facts the save policy gate judges.
pub(super) struct SaveRootFacts
{
    pub(super) adapter_present: bool,
    pub(super) has_save_root: bool,
}

pub(super) fn collect_save_item(game_root: &Path, profile_name: &str, items: &mut Vec<GateItem>)
{
    let policy = resolve_save_policy(game_root, profile_name, &SavePolicyOverrides::default());
    let mode = match policy.mode
    {
        crate::prelude::SaveBackupMode::Off => "off",
        crate::prelude::SaveBackupMode::Snapshot => "snapshot",
        crate::prelude::SaveBackupMode::Prompt => "prompt",
    };
    // A policy alone does not protect anything: the adapter must resolve the
    // save folder the snapshots are taken from.
    let adapter_present = crate::game::GameContext::resolve(game_root).has_resolved_game();
    let save_root = policy.save_root.as_ref();
    let save_status = save_policy_status(
        policy.mode,
        SaveRootFacts {
            adapter_present,
            has_save_root: save_root.is_some(),
        },
    );
    let status = save_status.status;
    let note = match policy.save_root.failure()
    {
        Some(reason) if policy.mode != crate::prelude::SaveBackupMode::Off =>
        {
            format!("; the save folder could not be looked up: {reason}")
        }
        _ => save_status.note.to_string(),
    };
    let mut evidence = Vec::new();
    if let Some(root) = save_root
    {
        evidence.push(format!("save root: {}", root.display()));
    }
    evidence.push(format!("backup dir: {}", policy.backup_dir.display()));
    items.push(GateItem {
        id: "saves".to_string(),
        title: "Save protection verified".to_string(),
        status,
        detail: format!("save policy: {mode}, retention {}{note}", policy.retention),
        evidence,
    });
}

/// A policy alone does not protect anything: with a supported install the
/// adapter must resolve the save folder the snapshots are taken from.
pub(super) fn save_policy_status(
    mode: crate::prelude::SaveBackupMode,
    facts: SaveRootFacts,
) -> SavePolicyStatus
{
    let adapter_present = facts.adapter_present;
    let has_save_root = facts.has_save_root;
    if mode == crate::prelude::SaveBackupMode::Off
    {
        return SavePolicyStatus { status: GateStatus::Attention, note: "; backups are disabled" };
    }
    if !adapter_present
    {
        return SavePolicyStatus { status: GateStatus::Ok, note: "" };
    }
    if !has_save_root
    {
        return SavePolicyStatus {
            status: GateStatus::Attention,
            note: "; no save root resolved, so snapshots cannot be taken (set --save-root)",
        };
    }
    return SavePolicyStatus { status: GateStatus::Ok, note: "" };
}
