
impl SanAndreasModUi
{

    pub(super) fn record_saves_now(&mut self)
    {
        let Some(policy) = self.save_panel.policy.clone() else {
            self.status = "resolve a save policy first".to_string();
            return;
        };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match record_current_saves(&game_root, &profile, &policy)
        {
            Ok(recorded) => {
                self.last_error = None;
                self.status = format!("recorded {recorded} save(s) for {profile}");
            }
            Err(err) => self.record_error(err),
        }
    }
}

