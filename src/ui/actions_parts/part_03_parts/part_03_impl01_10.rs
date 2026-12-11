
impl SanAndreasModUi
{

    /// Record the new per-file winner and refresh the list.
    fn show_winner_set(&mut self, profile: &str, pattern: &str, winner: &str)
    {
        self.inputs.winner_pattern.clear();
        self.inputs.winner_mod.clear();
        self.last_error = None;
        self.status = format!("{profile}: winner {pattern} = {winner}");
        self.refresh();
    
    }
}

