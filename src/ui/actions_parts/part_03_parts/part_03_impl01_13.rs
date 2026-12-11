
impl SanAndreasModUi
{

    /// Show that a per-file winner was cleared.
    fn show_winner_cleared(&mut self, profile: &str, pattern: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: winner cleared for {pattern}");
        self.refresh();
    
    }
}

