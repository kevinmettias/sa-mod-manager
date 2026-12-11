
impl SanAndreasModUi
{

    pub(super) fn set_active_selected_profile(&mut self)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("set active profile", |game_root| {
            set_active_profile(game_root, &profile)
        });
    }
}

