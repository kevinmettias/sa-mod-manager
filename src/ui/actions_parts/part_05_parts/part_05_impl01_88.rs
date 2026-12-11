
impl SanAndreasModUi
{

    /// Read the selected profile's copy-on-write environment status. The
    /// manifest can be large, so this is cached and refreshed on tab entry.
    pub(super) fn refresh_environment(&mut self)
    {
        let profile = self.selected_profile.clone();
        match environment_status(&self.game_root(), &profile)
        {
            Ok(status) => self.environment = Some((profile, status)),
            Err(err) =>
            {
                self.environment = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}

