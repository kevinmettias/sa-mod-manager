
impl SanAndreasModUi
{

    /// Load every game file this mod's external steps declare they write (the
    /// Steps tab's "External-tool writes" action), including targets only this
    /// mod writes. One profile-wide manifest scan per request, never per frame.
    pub(super) fn load_step_targets(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_manual_step_inventory(&game_root, &profile)
        {
            Ok(report) => self.step_targets_loaded(mod_id, report),
            Err(err) => self.record_error(err),
        }
    }
}

