
impl SanAndreasModUi
{

    pub(super) fn save_launch_args(&mut self)
    {
        // Space-separated tokens become launch arguments, matching `profile-args`;
        // double quotes keep one with spaces whole, as a shell would.
        let args = Executable::split_arguments(&self.inputs.launch_args);
        let profile = self.selected_profile.to_owned();
        self.run_action("saved launch args", |game_root| {
            set_profile_launch_args(game_root, &profile, args)
        });
    }
}

