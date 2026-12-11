
impl SanAndreasModUi
{

    pub(super) fn remove_skip_pattern(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_skip_file(&game_root, &profile, pattern, ProfileModActivation::Disabled)
        {
            Ok(())=> self.show_skip_removed(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}

