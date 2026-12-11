
impl SanAndreasModUi
{

    /// Show a mod version rollback and refresh its version list.
    fn show_mod_version_restored(&mut self, game_root: &Path, mod_id: &str, report: &ModRollbackReport)
    {
        let mut status = format!(
            "rolled back {} to {}",
            report.mod_id, report.restored_key
        );
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        if let Some(details) = self.mod_info.as_mut()
            && details.id == mod_id
        {
            details.versions = list_mod_versions(game_root, mod_id).ok();
        }
        // A built environment for the active profile would still hold
        // the old files; rebuild it so the next launch is correct.
        if let Some(note) = rollback_environment_note(game_root, mod_id)
        {
            status.push_str(&note);
        }
        self.last_error = None;
        self.status = status;
    
    }
}

