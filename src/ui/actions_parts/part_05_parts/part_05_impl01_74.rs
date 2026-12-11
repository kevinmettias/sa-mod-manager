
impl SanAndreasModUi
{

    pub(super) fn bind_save_set(&mut self, set: &str)
    {
        let profile = self.selected_profile.clone();
        match set_profile_save_set(&self.game_root(), &profile, Some(set))
        {
            Ok(())=> self.show_save_set_bound(&profile, set),
            Err(err) => self.record_error(err),
        }
    }
}

