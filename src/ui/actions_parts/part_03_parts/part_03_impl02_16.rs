
impl SanAndreasModUi
{

    /// Forget the recorded provider for one shared external target.
    pub(super) fn clear_step_provider(&mut self, target: &str, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_step_choice(&game_root, &profile, target)
        {
            Ok(removed) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: cleared step choice for {removed}");
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}

