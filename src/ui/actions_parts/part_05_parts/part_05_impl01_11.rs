
impl SanAndreasModUi
{

    /// Show that a profile no longer binds a save set.
    fn show_save_set_unbound(&mut self, profile: &str)
    {
        self.status = format!("{profile} no longer binds a save set");
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }
}

