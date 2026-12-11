
impl SanAndreasModUi
{

    pub(super) fn verify_environment_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        self.spawn_task(ctx, "verifying environment", move || {
            let verify_environment_value = verify_environment(&game_root, &profile);
            TaskResult::EnvironmentVerified(verify_environment_value)
        });
    }
}

