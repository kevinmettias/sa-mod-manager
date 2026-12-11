
impl SanAndreasModUi
{

    pub(super) fn delete_environment_now(&mut self, profile: &str)
    {
        match delete_environment(&self.game_root(), profile)
        {
            Ok(true) =>
            {
                self.status = format!("environment for {profile} moved to trash");
                self.refresh_environment();
            }
            Ok(false) => self.status = format!("no environment for {profile}"),
            Err(err) => self.record_error(err),
        }
    }
}

