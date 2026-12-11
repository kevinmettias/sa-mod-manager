
impl SanAndreasModUi
{

    /// Bind the selected profile to a launch variant (blank clears it). An
    /// explicit `--variant` at launch still wins over this.
    pub(super) fn save_profile_variant(&mut self)
    {
        let value = self.inputs.profiles.variant.trim().to_string();
        let variant = if value.is_empty() {
            None
        } else {
            Some(value)
        };
        let profile = self.selected_profile.to_owned();
        self.run_action("saved profile variant", |game_root| {
            set_profile_variant(game_root, &profile, variant)
        });
    }
}

