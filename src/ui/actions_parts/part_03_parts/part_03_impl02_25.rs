
impl SanAndreasModUi
{

    pub(super) fn add_ignore_pattern(&mut self)
    {
        let pattern = self.inputs.ignore_pattern.trim().to_string();
        if pattern.is_empty()
        {
            self.status = "enter a file pattern to ignore".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_ignore_file(&game_root, &profile, &pattern, ProfileModActivation::Enabled)
        {
            Ok(())=> self.show_ignore_added(&profile, &pattern),
            Err(err) => self.record_error(err),
        }
    }
}

