
impl SanAndreasModUi
{

    /// Show how many interrupted save sessions recovery completed.
    fn show_sessions_recovered(&mut self, reports: &[SaveSessionRecovery])
    {
        self.status =
            format!("recovered {} save session(s)", reports.len());
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }
}

