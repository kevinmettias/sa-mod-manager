
impl SanAndreasModUi
{

    pub(super) fn set_profile_online_policy_from_ui(&mut self, policy: OnlinePolicy)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("saved online policy", |game_root| {
            set_profile_online_policy(game_root, &profile, policy)
        });
    }
}

