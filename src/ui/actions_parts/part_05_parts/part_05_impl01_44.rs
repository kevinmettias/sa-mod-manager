
impl SanAndreasModUi
{

    /// Show the state backups for this game root.
    fn show_state_backups(&mut self, backups: Vec<StateBackupEntry>)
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

