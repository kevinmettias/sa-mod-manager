
impl SanAndreasModUi
{

    fn persist_separators(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        let profile = self.selected_profile.to_owned();
        if let Err(err) = write_separators(&state_root, &profile, &self.separators)
        {
            self.record_error(err);
        }
    }
}

