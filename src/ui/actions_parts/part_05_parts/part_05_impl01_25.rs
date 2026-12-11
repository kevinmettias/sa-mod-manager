
impl SanAndreasModUi
{

    /// Check confirmed update sources off the UI thread, honoring the configured
    /// library/profile scope. Badges refresh from the cache when it finishes.
    pub(super) fn check_updates_now(&mut self, ctx: &egui::Context)
    {
        if self.is_busy()
        {
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let profile_scope = crate::settings::update_check_scope() == "profile";
        self.spawn_task(ctx, "checking for updates", move || {
            TaskResult::UpdateCheck(if profile_scope
            {
                check_updates_in_profile(&game_root, &profile)
            }
            else
            {
                check_updates(&game_root)
            })
        });
    }
}

