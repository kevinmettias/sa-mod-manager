//! The profile's save backup policy and save snapshots: refreshing, editing the policy, snapshotting and restoring.

use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
};
use super::{resolve_save_policy, SavePolicyOverrides, list_save_snapshots, save_history, SaveBackupMode, PathBuf, set_profile_save_policy, acquire_run_lock, restore_save_snapshot, ForceMode, snapshot_saves};
use crate::prelude::scan_saves_for_rules;

impl SanAndreasModUi
{

    pub(in crate::ui) fn refresh_saves(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let policy = resolve_save_policy(&game_root, &profile, &SavePolicyOverrides::default());
        let saves = match &policy.save_root
        {
            // Match the CLI: scan for the install's adapter (SA slots vs GTA IV
            // SGTA4xx / Saints Row), not the SA pattern only.
            Some(root) =>
            {
                let rules = policy.save_rules();
                scan_saves_for_rules(root, rules.as_ref()).unwrap_or_default()
            }
            None => Vec::new(),
        };
        self.save_panel.policy = Some(policy.clone());
        self.save_panel.snapshots = list_save_snapshots(&policy.backup_dir);
        self.inputs.save.mode = policy.mode.label().to_string();
        self.inputs.save.root_input = policy
            .save_root
            .as_ref()
            .map(|path| path.display().to_string())
            .unwrap_or_default();
        self.inputs.save.backup_dir_input = policy.backup_dir.display().to_string();
        self.inputs.save.retention_input = policy.retention.to_string();
        self.save_panel.files = saves;
        self.save_panel.provenance = save_history(&game_root);
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn save_profile_save_policy_from_ui(&mut self)
    {
        let mode = match SaveBackupMode::from_name(&self.inputs.save.mode)
        {
            Some(mode) => mode,
            None => {
                self.status = "save mode must be off, snapshot, or prompt".to_string();
                return;
            }
        };
        let retention = if self.inputs.save.retention_input.trim().is_empty()
        {
            None
        }
        else
        {
            match self.inputs.save.retention_input.trim().parse::<usize>()
            {
                Ok(value) => Some(value),
                Err(_) => {
                    self.status = "retention must be a positive integer".to_string();
                    return;
                }
            }
        };
        let root = self.inputs.save.root_input.trim();
        let backup = self.inputs.save.backup_dir_input.trim();
        let overrides = SavePolicyOverrides {
            mode: Some(mode),
            save_root: (!root.is_empty()).then(|| PathBuf::from(root)),
            backup_dir: (!backup.is_empty()).then(|| PathBuf::from(backup)),
            retention,
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &overrides)
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy saved");
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn clear_profile_save_policy(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &SavePolicyOverrides::default())
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy cleared");
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_restore_save_snapshot(&mut self, snapshot: &str)
    {
        self.request_confirm(PendingConfirm {
            title: "Restore save snapshot".to_string(),
            message: format!(
                "Overwrite live saves with snapshot `{snapshot}`? The current saves are copied first; a newer live save is refused unless 'Allow overwriting newer saves' is checked."
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreSave(snapshot.to_string()),
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn restore_save_snapshot_now(&mut self, snapshot: &str)
    {
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let force = self.save_panel.force_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| restore_save_snapshot(&game_root, &policy, snapshot, ForceMode::from_force(force)));
        match result
        {
            Ok(result) => {
                self.last_error = None;
                self.status = format!(
                    "restored {} file(s) from {}",
                    result.restored, result.snapshot
                );
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn snapshot_saves_now(&mut self)
    {
        self.refresh_saves();
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let Some(policy) = self.save_panel.policy.clone() else {
            return;
        };
        match snapshot_saves(&game_root, &profile, &policy, "manual-ui")
        {
            Ok(Some(snapshot)) => {
                self.status = format!("save snapshot: {}", snapshot.directory);
                self.last_error = None;
            }
            Ok(None) => {
                self.status = "save snapshot: none (disabled or no save files)".to_string();
            }
            Err(err) => {
                self.last_error = Some(err.to_string());
            }
        }
        self.refresh_saves();
    }
}
