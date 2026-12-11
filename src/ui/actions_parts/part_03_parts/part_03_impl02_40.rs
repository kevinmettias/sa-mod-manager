
impl SanAndreasModUi
{

    pub(super) fn check_preflight(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match preflight_profile(&game_root, &profile, ForceMode::Unforced)
        {
            Ok(outcome)=> self.show_preflight(&profile, &outcome),
            Err(err) => {
                self.summaries.preflight = None;
                self.preflight_blocked = false;
                self.record_error(err);
            }
        }
    }
}

