
impl SanAndreasModUi
{

    /// Show a newly created state backup.
    fn show_state_backup_created(&mut self, entry: &StateBackupEntry)
    {
        self.last_error = None;
        self.state_backup_selected = entry.id.clone();
        self.status = format!("state backup {} created ({} files)", entry.id, entry.files);
        self.refresh_state_backups();
    
    }
}

