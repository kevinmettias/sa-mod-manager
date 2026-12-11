
impl SanAndreasModUi
{

    pub(super) fn launch_environment_now(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match launch_environment(&game_root, &profile, LaunchWait::Detach)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status =
                    format!("launched isolated environment (pid {})", report.pid);
            }
            Err(err) => self.record_error(err),
        }
    }
}

