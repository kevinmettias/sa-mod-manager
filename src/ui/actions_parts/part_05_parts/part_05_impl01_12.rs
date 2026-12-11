
impl SanAndreasModUi
{

    /// Show a manual capture into the bound save set.
    fn show_save_set_captured(&mut self, set: &str, captured: &SaveSetRevision)
    {
        self.status = format!(
            "captured {} into save set {set}",
            captured.id
        );
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();
    
    }
}

