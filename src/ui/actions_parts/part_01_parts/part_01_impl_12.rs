
impl SanAndreasModUi
{

    fn persist_modloader_overrides(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        let profile = self.selected_profile.to_owned();
        if let Err(err) =
            write_modloader_overrides(&state_root, &profile, &self.modloader_overrides)
        {
            self.record_error(err);
        }
    }
}

