
impl SanAndreasModUi
{

    pub(super) fn save_launch_args(&mut self)
    {
        // Space-separated tokens become launch arguments, matching `profile-args`.
        let args: Vec<String> = self
            .inputs.launch_args
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launch args", |game_root| {
            set_profile_launch_args(game_root, &profile, args)
        });
    }
}

