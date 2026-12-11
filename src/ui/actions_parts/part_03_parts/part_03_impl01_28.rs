
impl SanAndreasModUi
{

    pub(super) fn save_profile_root_target(&mut self, edit: ProfileRootTargetEdit<'_>)
    {
        let mod_id = edit.mod_id;
        let source = edit.source;
        let target = edit.target;
        let profile = self.selected_profile.to_owned();
        let mod_id = mod_id.to_string();
        let source = source.to_string();
        let target = target.to_string();
        self.run_action("retargeted install root", |game_root| {
            let selector = ProfileRootSelector {
                profile_name: &profile,
                mod_id: &mod_id,
                source: &source,
            };
            set_profile_root_target(game_root, selector, &target)
        });
    }
}

