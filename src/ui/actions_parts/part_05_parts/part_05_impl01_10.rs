
impl SanAndreasModUi
{

    /// Show that a profile was bound to a save set.
    fn show_save_set_bound(&mut self, profile: &str, set: &str)
    {
        self.status = format!("{profile} is bound to save set {set}");
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
    
    }
}

