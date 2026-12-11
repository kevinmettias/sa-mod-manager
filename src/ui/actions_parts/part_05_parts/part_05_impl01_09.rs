
impl SanAndreasModUi
{

    /// Show a save set created from the live saves.
    fn show_save_set_created(&mut self, created: &SaveSetSummary)
    {
        self.inputs.save.new_set.clear();
        self.status = format!(
            "created save set {} ({} revision(s))",
            created.name, created.revisions
        );
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
    
    }
}

