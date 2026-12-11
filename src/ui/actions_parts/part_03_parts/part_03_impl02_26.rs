
impl SanAndreasModUi
{

    pub(super) fn remove_ignore_pattern(&mut self, pattern: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_ignore_file(&game_root, &profile, pattern, ProfileModActivation::Disabled)
        {
            Ok(())=> self.show_ignore_removed(&profile, pattern),
            Err(err) => self.record_error(err),
        }
    }
}

