
impl SanAndreasModUi
{

    /// Record which provider's package to apply for one shared external target,
    /// then reload the list so the decision shows immediately.
    pub(super) fn choose_step_provider(&mut self, target: &str, provider: &str, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_step_choice(&game_root, &profile, target, provider)
        {
            Ok(choice) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: apply {} for {}",
                    choice.chosen.unwrap_or_default(),
                    choice.target
                );
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}

