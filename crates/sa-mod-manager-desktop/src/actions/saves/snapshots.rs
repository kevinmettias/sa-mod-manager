//! The profile's save backup policy and save snapshots: refreshing, editing the policy, snapshotting and restoring.

use super::super::super::window::{
    ConfirmAction, PendingConfirm, ManagerWindow,
};
use super::{resolve_save_policy, SavePolicyOverrides, list_save_snapshots, save_history, SaveBackupMode, PathBuf, set_profile_save_policy, acquire_run_lock, restore_save_snapshot, ForceMode, snapshot_saves};
use crate::typed_path::typed_path;
use crate::prelude::{ResolvedSavePolicy, SnapshotOrigin, local_datetime, log_warn, scan_saves_for_rules};
use crate::workspace::{newest_saves_in_snapshots, order_newest_first, play_history_with, profile_set_history};

/// The backup settings as the fields show them: the mode, the save folder, the backup
/// folder and how many copies stay.
fn fields_of(policy: &ResolvedSavePolicy) -> [String; 4]
{
    let save_root = policy.save_root.as_ref().map(|path| return path.display().to_string()).unwrap_or_default();
    return [policy.mode.label().to_string(), save_root, policy.backup_dir.display().to_string(), policy.retention.to_string()];
}

impl ManagerWindow
{
    fn typed_save_policy(&self) -> [String; 4]
    {
        let typed = &self.inputs.save;
        return [&typed.mode, &typed.root_input, &typed.backup_dir_input, &typed.retention_input].map(|field| return field.trim().to_string());
    }

    /// Whether the fields hold something else than what is kept.
    pub(crate) fn is_save_policy_changed(&self) -> bool
    {
        return self.save_panel.policy.as_ref().is_some_and(|policy| return fields_of(policy) != self.typed_save_policy());
    }

    /// Read the settings, the saves and their copies again. What somebody typed into the
    /// fields and did not save yet stays, as long as it is about the same profile.
    pub(crate) fn refresh_saves(&mut self)
    {
        let subject = [self.inputs.game_root.clone(), self.selected_profile.clone()];
        let is_typed = self.save_panel.policy_of.as_ref() == Some(&subject) && self.is_save_policy_changed();
        let policy = resolve_save_policy(&self.game_root(), &self.selected_profile, &SavePolicyOverrides::default());
        let fields = fields_of(&policy);
        self.save_panel.policy = Some(policy);
        self.save_panel.policy_of = Some(subject);
        self.refresh_save_files();
        if !is_typed
        {
            let typed = &mut self.inputs.save;
            [typed.mode, typed.root_input, typed.backup_dir_input, typed.retention_input] = fields;
        }
    }

    /// The same, with the fields as they are kept now.
    fn refresh_save_policy(&mut self)
    {
        self.save_panel.policy_of = None;
        self.refresh_saves();
    }

    /// Read the save folder, the snapshots and the history again. The policy
    /// fields the user may be typing in are left alone.
    pub(crate) fn refresh_save_files(&mut self)
    {
        let game_root = self.game_root();
        let Some(policy) = &self.save_panel.policy else
        {
            return;
        };
        let listed = policy.save_root.folder().and_then(|root| {
            // Match the CLI: scan for the install's adapter (SA slots vs GTA IV
            // SGTA4xx / Saints Row), not the SA pattern only.
            return match root
            {
                Some(root) => scan_saves_for_rules(root, policy.save_rules().as_ref()),
                None => Ok(Vec::new()),
            };
        });
        let (mut saves, failure) = match listed
        {
            Ok(saves) => (saves, None),
            Err(error) => (Vec::new(), Some(error)),
        };
        order_newest_first(&game_root, &mut saves);
        // Only this game's: a restore refuses a snapshot of another folder.
        self.save_panel.snapshots =
            list_save_snapshots(&policy.backup_dir, policy.save_root.as_ref().map(PathBuf::as_path));
        self.save_panel.snapshot_saves = newest_saves_in_snapshots(&game_root, policy).unwrap_or_else(|error| {
            log_warn!("what the snapshots hold is not shown: {error}");
            return Default::default();
        });
        self.save_panel.files = saves;
        let set = profile_set_history(&game_root, &self.selected_profile);
        self.save_panel.history = match &set
        {
            // The error stands where the set is listed.
            Err(_) => None,
            Ok(set) => play_history_with(set.as_ref(), &game_root, &self.selected_profile).unwrap_or_else(|error| {
                log_warn!("the saves the profile had cannot be listed: {error}");
                return None;
            }),
        };
        self.save_panel.set = Some(set.map_err(|error| return error.to_string()));
        self.save_panel.files_error = failure.as_ref().map(ToString::to_string);
        self.save_panel.provenance = save_history(&game_root);
        self.save_panel.newest = Some(self.save_source.newest(&game_root).read().map(|save| return save.label));
        // A list that could not be read looks like an empty folder, so the
        // reason is shown with it.
        if let Some(error) = failure
        {
            self.record_error(error);
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn save_profile_save_policy_from_ui(&mut self)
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
        let root = typed_path(&self.inputs.save.root_input);
        let backup = typed_path(&self.inputs.save.backup_dir_input);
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
                self.refresh_save_policy();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn clear_profile_save_policy(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &SavePolicyOverrides::default())
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy cleared");
                self.refresh_save_policy();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn request_restore_save_snapshot(&mut self, snapshot: &str)
    {
        let taken = self.save_panel.snapshots.iter().find(|known| return known.id == snapshot);
        let named = taken.map_or_else(|| return snapshot.to_string(), |taken| return local_datetime(taken.created_unix));
        self.request_confirm(PendingConfirm {
            title: "Restore save snapshot".to_string(),
            message: format!(
                "Put the saves of {named} in place of those the game has now? The ones of now are copied first. A save that is newer than its copy stays, unless “Allow overwriting newer saves” is on."
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreSave(snapshot.to_string()),
        });
    }
}

impl ManagerWindow
{

    pub(crate) fn restore_save_snapshot_now(&mut self, snapshot: &str)
    {
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let force = self.save_panel.force_restore;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| {
                let force = ForceMode::from_force(force);
                return restore_save_snapshot(&game_root, &policy, snapshot, force, SnapshotOrigin::CurrentFolder);
            });
        match result
        {
            Ok(result) => {
                self.last_error = None;
                self.status = match &result.save_set
                {
                    Some(set) => format!(
                        "restored {} file(s) from {} into save set {set}, whose next launch starts from them; the save folder holds other saves",
                        result.restored, result.snapshot
                    ),
                    None => format!("restored {} file(s) from {}", result.restored, result.snapshot),
                };
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    pub(crate) fn snapshot_saves_now(&mut self)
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
