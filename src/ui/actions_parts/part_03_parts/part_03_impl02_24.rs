
impl SanAndreasModUi
{

    pub(super) fn remove_file_winner(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_winner(&game_root, &profile, pattern, None)
        {
            Ok(())=> self.show_winner_cleared(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}

