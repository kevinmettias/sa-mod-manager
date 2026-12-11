
impl SanAndreasModUi
{

    pub(super) fn clear_profile_save_policy(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_save_policy(&game_root, &profile, &SavePolicyOverrides::default())
        {
            Ok(()) => {
                self.last_error = None;
                self.status = format!("{profile}: save policy cleared");
                self.refresh_saves();
            }
            Err(err) => self.record_error(err),
        }
    }
}

