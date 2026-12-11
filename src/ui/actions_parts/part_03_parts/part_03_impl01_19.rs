
impl SanAndreasModUi
{

    pub(super) fn set_all_selected_profile_mods(&mut self, activation: ProfileModActivation)
    {
        let profile = self.selected_profile.to_owned();
        let label = activation.label();
        self.run_action(&format!("{label} all mods"), |game_root| {
            set_all_profile_mods(game_root, &profile, activation)
        });
    }
}

