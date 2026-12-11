
impl SanAndreasModUi
{

    pub(super) fn delete_selected_profile(&mut self, name: &str)
    {
        let name = name.to_string();
        self.run_action("deleted profile", |game_root| {
            delete_profile(game_root, &name)
        });
        // Fall back to `default` only if the delete actually happened.
        if self.last_error.is_none()
        {
            self.select_profile_after_action("default".to_string());
        }
    }
}

