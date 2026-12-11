
impl SanAndreasModUi
{

    /// Load the profile's key=value configs for the remix form's discovery
    /// list (the configs command's data).
    pub(super) fn load_profile_configs(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match list_profile_configs(
            &game_root,
            &profile,
            ConfigFilter {
                pattern: None,
                from_mod: None,
            },
        )
        {
            Ok(configs) =>
            {
                self.last_error = None;
                self.status = format!("{} config(s) in {profile}", configs.len());
                self.profile_panel.configs = Some(configs);
            }
            Err(err) => self.record_error(err),
        }
    }
}

