
impl SanAndreasModUi
{

    /// Run the same review/compat preflight as the CLI and show the result.
    pub(super) fn add_file_winner(&mut self)
    {
        let pattern = self.inputs.winner_pattern.trim().to_string();
        let winner = self.inputs.winner_mod.trim().to_string();
        if pattern.is_empty() || winner.is_empty()
        {
            self.status = "enter both a destination pattern and a winning mod id".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_winner(&game_root, &profile, &pattern, Some(&winner))
        {
            Ok(())=> self.show_winner_set(&profile, &pattern, &winner),
            Err(err) => self.record_error(err),
        }
    }
}

