
impl SanAndreasModUi
{

    pub(super) fn unbind_save_set(&mut self)
    {
        let profile = self.selected_profile.clone();
        match set_profile_save_set(&self.game_root(), &profile, None)
        {
            Ok(())=> self.show_save_set_unbound(&profile),
            Err(err) => self.record_error(err),
        }
    }
}

