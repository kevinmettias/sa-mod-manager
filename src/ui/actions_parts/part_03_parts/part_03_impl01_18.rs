
impl SanAndreasModUi
{

    pub(super) fn rename_selected_profile(&mut self)
    {        if self.inputs.profiles.rename.trim().is_empty()
        {
            self.status = "new profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&self.inputs.profiles.rename);
        let new_name = result.name;
        let note = result.note;
        let old = self.selected_profile.to_owned();
        let target = new_name.clone();
        self.run_action("renamed profile", |game_root| {
            rename_profile(game_root, ProfileRenameRequest { old_name: &old, new_name: &target })
        });
        if self.last_error.is_none()
        {
            self.select_profile_after_action(new_name);
        }
        self.inputs.profiles.rename.clear();
        self.note_name_normalization(note);
    }
}

