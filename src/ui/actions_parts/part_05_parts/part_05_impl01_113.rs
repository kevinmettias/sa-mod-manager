
impl SanAndreasModUi
{

    pub(super) fn adopt_installed_state(&mut self)
    {
        let game_root = self.game_root();
        let name = self.inputs.profiles.adopt.trim().to_string();
        let name = if name.is_empty() {
            format!("adopted-{}", unix_now())
        } else {
            name
        };
        let activate = self.inputs.adopt_activate;
        let merge = self.inputs.adopt_merge;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| apply_adopt(
                &game_root,
                &name,
                if activate
                {
                    Activation::Activate
                }
                else
                {
                    Activation::LeaveInactive
                },
                if merge
                {
                    ProfileMerge::Merge
                }
                else
                {
                    ProfileMerge::RefuseExisting
                },
            ));
        match result
        {
            Ok(result)=> self.show_adopted_profile(&result),
            Err(err) => self.record_error(err),
        }
    }
}

