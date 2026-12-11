
impl SanAndreasModUi
{

    /// Show that an ignore pattern was removed.
    fn show_ignore_removed(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: no longer ignore {pattern}");
        self.refresh();
    
    }
}

