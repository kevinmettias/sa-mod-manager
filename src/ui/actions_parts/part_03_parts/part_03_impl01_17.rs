
impl SanAndreasModUi
{

    /// Show that a skip pattern was removed.
    fn show_skip_removed(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: no longer skip {pattern}");
        self.refresh();
    
    }
}

