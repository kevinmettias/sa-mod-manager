
impl SanAndreasModUi
{

    pub(super) fn set_deployment_mode(&mut self, mode: DeploymentMode)
    {
        let game_root = self.game_root();
        let profile_name = self.selected_profile.clone();
        match set_profile_deployment(&game_root, &profile_name, mode)
        {
            Ok(()) =>
            {
                self.status = format!(
                    "{profile_name}: deployment mode {}",
                    mode.as_key()
                );
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

