
impl SanAndreasModUi
{

    pub(super) fn save_launch_executable(&mut self)
    {
        let value = self.inputs.launch_executable.trim().to_string();
        let launcher = if value.is_empty() { None } else { Some(value) };
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launcher", |game_root| {
            set_profile_launch_executable(game_root, &profile, launcher)
        });
    }
}

