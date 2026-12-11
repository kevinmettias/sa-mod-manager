
impl SanAndreasModUi
{

    pub(super) fn save_profile_display(&mut self)
    {
        let profile = self.selected_profile.clone();
        let title = self.profile_panel.title_edit.clone();
        let description = self.profile_panel.description_edit.clone();
        match set_profile_display(
            &self.game_root(),
            &profile,
            Some(title.as_str()),
            Some(description.as_str()),
        )
        {
            Ok(()) =>
            {
                self.status = format!("updated profile title for {profile}");
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

