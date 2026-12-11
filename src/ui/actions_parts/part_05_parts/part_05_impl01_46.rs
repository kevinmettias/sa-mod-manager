
impl SanAndreasModUi
{

    /// Show a restored state backup.
    fn show_state_backup_restored(&mut self, id: &str, report: &StateBackupRestoreReport)
    {
        self.last_error = None;
        self.status = format!(
            "restored state backup {} ({} files; pre-restore {})",
            id, report.restored, report.pre_restore
        );
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.refresh_state_backups();
    
    }
}

