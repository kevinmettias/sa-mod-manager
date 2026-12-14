//! Destructive actions held for modal confirmation, and running one once the user confirms it.

use super::{PendingRunRecord, SanAndreasModUi};

/// A destructive action awaiting user confirmation in a modal dialog.
pub(in crate::ui) struct PendingConfirm
{
    pub(in crate::ui) title: String,
    pub(in crate::ui) message: String,
    pub(in crate::ui) confirm_label: String,
    pub(in crate::ui) action: ConfirmAction,
}

pub(in crate::ui) enum ConfirmAction
{
    RemoveMod(String),
    RemoveLibraryMod(String),
    RestoreSave(String),
    PruneModloaderProfiles,
    CleanSelectedRun,
    CleanRunRecord(PendingRunRecord),
    CleanFinishedRuns,
    DeleteProfile(String),
    RestoreTrash(String),
    RestoreStateBackup(String),
    EmptyTrash,
    RecoverInstall,
    RollbackMod { mod_id: String, key: String },
    RollbackUpdateBatch(String),
    DetectUpdateSources,
    RecoverSaveSessions,
    DeleteEnvironment(String),
    UnlinkDevPackage(String),
}

impl SanAndreasModUi
{

    /// Queue a destructive action for modal confirmation instead of running it.
    pub(in crate::ui) fn request_confirm(&mut self, pending_confirm: PendingConfirm)
    {
        self.pending_confirm = Some(pending_confirm);
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn run_confirmed_action(&mut self, action: ConfirmAction)
    {
        match action
        {
            ConfirmAction::RemoveMod(mod_id) => self.remove_mod_from_profile(&mod_id),
            ConfirmAction::RemoveLibraryMod(mod_id) => self.remove_mod_from_library(&mod_id),
            ConfirmAction::RestoreSave(snapshot) => self.restore_save_snapshot_now(&snapshot),
            ConfirmAction::PruneModloaderProfiles => self.prune_modloader_profiles(),
            ConfirmAction::CleanSelectedRun => self.cleanup_pending_run(),
            ConfirmAction::CleanRunRecord(record) => self.cleanup_pending_run_record(record),
            ConfirmAction::CleanFinishedRuns => self.cleanup_stale_pending_runs(),
            ConfirmAction::DeleteProfile(name) => self.delete_selected_profile(&name),
            ConfirmAction::RestoreTrash(name) => self.restore_trash_batch(&name),
            ConfirmAction::RestoreStateBackup(id) => self.restore_state_backup_now(&id),
            ConfirmAction::EmptyTrash => self.empty_trash_now(),
            ConfirmAction::RecoverInstall => self.recover_install_now(),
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
