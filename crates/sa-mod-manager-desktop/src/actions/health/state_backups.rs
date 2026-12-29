//! State backups of the game root: listing, creating, verifying, restoring and pruning them.

use super::super::super::window::{
    ConfirmAction, PendingConfirm, ManagerWindow,
};
use super::{StateBackupEntry, StateBackupRestoreReport, list_state_backups, StateBackupTarget, create_state_backup, verify_state_backup, restore_state_backup, prune_state_backups};

impl ManagerWindow
{

    /// Show the state backups for this game root.
    pub(in crate::actions) fn show_state_backups(&mut self, backups: Vec<StateBackupEntry>)
    {
        self.last_error = None;
        if self.state_backup_selected.is_empty()
            && let Some(first) = backups.first()
        {
            self.state_backup_selected = first.id.clone();
        }
        self.state_backups = backups;
        self.state_backups_checked = true;

    }
}

impl ManagerWindow
{

    /// Show a newly created state backup.
    pub(in crate::actions) fn show_state_backup_created(&mut self, entry: &StateBackupEntry)
    {
        self.last_error = None;
        self.state_backup_selected = entry.id.clone();
        self.status = format!("A copy of the manager's records was made, with {} files", entry.files);
        self.refresh_state_backups();

    }
}

impl ManagerWindow
{

    /// Show a restored state backup.
    pub(in crate::actions) fn show_state_backup_restored(&mut self, id: &str, report: &StateBackupRestoreReport)
    {
        self.last_error = None;
        self.status = format!(
            "{} files were put back from the copy {id}. What was there before is kept as {}",
            report.restored, report.pre_restore
        );
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.refresh_state_backups();

    }
}

impl ManagerWindow
{
    pub(crate) fn refresh_state_backups(&mut self)
    {
        let game_root = self.game_root();
        match list_state_backups(StateBackupTarget::Game(&game_root))
        {
            Ok(backups)=> self.show_state_backups(backups),
            Err(err) => self.record_error(err),
        }
    }

    pub(crate) fn create_state_backup_now(&mut self)
    {
        let game_root = self.game_root();
        match create_state_backup(StateBackupTarget::Game(&game_root), "ui", "manual")
        {
            Ok(entry)=> self.show_state_backup_created(&entry),
            Err(err) => self.record_error(err),
        }
    }

    pub(crate) fn verify_state_backup_selected(&mut self)
    {
        let id = self.state_backup_selected.clone();
        if id.is_empty()
        {
            self.status = "Choose a copy first".to_string();
            return;
        }
        let game_root = self.game_root();
        match verify_state_backup(StateBackupTarget::Game(&game_root), &id)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = if report.ok
                {
                    format!("The copy {id} is whole")
                }
                else
                {
                    format!(
                        "The copy {id} is damaged: {} files are missing and {} differ",
                        report.missing.len(),
                        report.corrupt.len()
                    )
                };
            }
            Err(err) => self.record_error(err),
        }
    }

    pub(crate) fn request_restore_state_backup(&mut self, id: &str)
    {
        self.pending_confirm = Some(PendingConfirm {
            title: "Restore manager state".to_string(),
            message: format!(
                "Replace profiles, mod configs and metadata with state backup {id}? \
                 A pre-restore backup is taken first; game files and the mod library are \
                 not changed by this restore."
            ),
            confirm_label: "Restore".to_string(),
            action: ConfirmAction::RestoreStateBackup(id.to_string()),
        });
    }

    pub(crate) fn restore_state_backup_now(&mut self, id: &str)
    {
        let game_root = self.game_root();
        match restore_state_backup(StateBackupTarget::Game(&game_root), id)
        {
            Ok(report)=> self.show_state_backup_restored(id, &report),
            Err(err) => self.record_error(err),
        }
    }

    pub(crate) fn request_prune_state_backups(&mut self)
    {
        let kept = crate::settings::state_backup_keep();
        self.request_confirm(PendingConfirm {
            title: "Prune the state backups".to_string(),
            message: format!("Only the newest {kept} copies stay. What only the older ones hold is deleted for good."),
            confirm_label: "Prune".to_string(),
            action: ConfirmAction::PruneStateBackups,
        });
    }

    pub(crate) fn prune_state_backups_now(&mut self)
    {
        let game_root = self.game_root();
        match prune_state_backups(
            StateBackupTarget::Game(&game_root),
            crate::settings::state_backup_keep(),
        )
        {
            Ok(moved) =>
            {
                self.last_error = None;
                self.status = format!("pruned {moved} state backup(s)");
                self.refresh_state_backups();
            }
            Err(err) => self.record_error(err),
        }
    }

}
