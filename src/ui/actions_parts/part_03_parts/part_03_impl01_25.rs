
impl SanAndreasModUi
{

    /// Declare whether the selected profile is for online or single-player play.
    pub(super) fn acknowledge_online_risk_from_ui(&mut self, acknowledged: bool)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_profile_online_risk_acknowledged(
            &game_root,
            &profile,
            if acknowledged
            {
                ProfileModActivation::Enabled
            }
            else
            {
                ProfileModActivation::Disabled
            },
        )
        {
            Ok(()) =>
            {
                self.last_error = None;
                self.status = if acknowledged
                {
                    "acknowledged online play with this profile's mods".to_string()
                }
                else
                {
                    "online risk acknowledgement cleared".to_string()
                };
            }
            Err(err) => self.record_error(err),
        }
    }
}

