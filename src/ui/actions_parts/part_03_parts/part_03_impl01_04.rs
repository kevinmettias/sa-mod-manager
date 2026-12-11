
impl SanAndreasModUi
{

    pub(super) fn copy_selected_profile(&mut self)
    {
        if self.inputs.profiles.copy.trim().is_empty()
        {
            self.status = "destination profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&self.inputs.profiles.copy);
        let dest = result.name;
        let note = result.note;
        let source = self.selected_profile.to_owned();
        let target = dest.clone();
        self.run_action("copied profile", |game_root| {
            copy_profile(game_root, ProfileCopyRequest { source_name: &source, dest_name: &target })
        });
        if self.last_error.is_none()
        {
            self.select_profile_after_action(dest);
        }
        self.inputs.profiles.copy.clear();
        self.note_name_normalization(note);
    }
}

