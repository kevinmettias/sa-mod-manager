
impl SanAndreasModUi
{

    pub(super) fn add_skip_pattern(&mut self)
    {
        let pattern = self.inputs.skip_pattern.trim().to_string();
        if pattern.is_empty()
        {
            self.status = "enter a file pattern to skip".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_skip_file(&game_root, &profile, &pattern, ProfileModActivation::Enabled)
        {
            Ok(())=> self.show_skip_added(&profile, &pattern),
            Err(err) => self.record_error(err),
        }
    }
}

