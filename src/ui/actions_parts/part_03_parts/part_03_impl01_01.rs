
impl SanAndreasModUi
{

    pub(super) fn create_profile(&mut self)
    {
        let name = self.inputs.profiles.new.trim().to_string();
        if name.is_empty()
        {
            self.status = "profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&name);
        let profile_name = result.name;
        let note = result.note;
        self.run_action("created profile", |game_root| {
            create_profile(game_root, &profile_name)
        });
        // Only follow the picker to the new profile when it was actually created.
        if self.last_error.is_none()
        {
            self.select_profile_after_action(profile_name);
        }
        self.inputs.profiles.new.clear();
        self.note_name_normalization(note);
    }
}

