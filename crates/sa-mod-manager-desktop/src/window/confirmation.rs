//! Destructive actions held for modal confirmation, and running one once the user confirms it.

use super::{PendingRunRecord, ManagerWindow};

/// A destructive action awaiting user confirmation in a modal dialog.
pub(crate) struct PendingConfirm
{
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) confirm_label: String,
    pub(crate) action: ConfirmAction,
}

pub(crate) enum ConfirmAction
{
    RemoveMod(String),
    RemoveLibraryMod(String),
    RestoreSave(String),
    PruneFolderLoaderProfiles,
    CleanRunRecord(PendingRunRecord),
    CleanFinishedRuns,
    DeleteProfile(String),
    RestoreTrash(String),
    RestoreStateBackup(String),
    EmptyTrash,
    CollectOldRuns,
    PruneStateBackups,
    ClearNexusKey,
    RecoverInstall,
    InstallLoaderFiles(String),
    TakeOutLoaderFiles(String),
    RollbackMod { mod_id: String, key: String },
    RollbackUpdateBatch(String),
    DetectUpdateSources,
    RecoverSaveSessions,
    DeleteEnvironment(String),
    UnlinkDevPackage(String),
    /// The programs of the game run without what Windows chose for them.
    TakeCompatibilityModeAway,
}

impl ManagerWindow
{

    /// Whether the window waits for an answer. The question is about the game and
    /// the profile that were open when it was asked, so neither may change first.
    pub(crate) fn is_asking(&self) -> bool
    {
        return self.pending_confirm.is_some()
            || self.pending_vault_choice.is_some()
            || self.launch.pending_managed.is_some()
            || self.update.plan.is_some()
            || self.protection.question.is_some()
            || self.apply_review.is_some()
            || self.leaving.question.is_some();
    }

    /// Queue a destructive action for modal confirmation instead of running it.
    pub(crate) fn request_confirm(&mut self, pending_confirm: PendingConfirm)
    {
        self.pending_confirm = Some(pending_confirm);
    }
}

impl ManagerWindow
{

    pub(crate) fn run_confirmed_action(&mut self, action: ConfirmAction)
    {
        match action
        {
            ConfirmAction::RemoveMod(mod_id) => self.remove_mod_from_profile(&mod_id),
            ConfirmAction::RemoveLibraryMod(mod_id) => self.remove_mod_from_library(&mod_id),
            ConfirmAction::RestoreSave(snapshot) => self.restore_save_snapshot_now(&snapshot),
            ConfirmAction::PruneFolderLoaderProfiles => self.prune_folder_loader_profiles(),
            ConfirmAction::CleanRunRecord(record) => self.cleanup_pending_run_record(record),
            ConfirmAction::CleanFinishedRuns => self.cleanup_stale_pending_runs(),
            ConfirmAction::DeleteProfile(name) => self.delete_selected_profile(&name),
            ConfirmAction::RestoreTrash(name) => self.restore_trash_batch(&name),
            ConfirmAction::RestoreStateBackup(id) => self.restore_state_backup_now(&id),
            ConfirmAction::EmptyTrash => self.empty_trash_now(),
            ConfirmAction::CollectOldRuns => self.collect_old_runs(),
            ConfirmAction::TakeCompatibilityModeAway => self.take_compatibility_mode_away(),
            ConfirmAction::PruneStateBackups => self.prune_state_backups_now(),
            ConfirmAction::ClearNexusKey => self.clear_nexus_key_now(),
            ConfirmAction::RecoverInstall => self.recover_install_now(),
            ConfirmAction::InstallLoaderFiles(mod_id) => self.install_loader_files(&mod_id),
            ConfirmAction::TakeOutLoaderFiles(mod_id) => self.take_out_loader_files(&mod_id),
            ConfirmAction::RollbackMod { mod_id, key } => {
                self.rollback_mod_now(&mod_id, &key)
            }
            ConfirmAction::DeleteEnvironment(profile) => {
                self.delete_environment_now(&profile)
            }
            ConfirmAction::UnlinkDevPackage(id) => {
                self.unlink_dev_package_now(&id)
            }
            ConfirmAction::RollbackUpdateBatch(batch_id) => {
                self.rollback_update_batch_now(&batch_id)
            }
            ConfirmAction::DetectUpdateSources => self.detect_all_update_sources_now(),
            ConfirmAction::RecoverSaveSessions => self.recover_save_sessions_now(),
        }
    }
}
