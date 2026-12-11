
impl SanAndreasModUi
{

    /// Load the settings that differ between a deployed config's winner and a
    /// losing provider, for the Play panel's preset remix form.
    pub(super) fn preview_preset_difference(&mut self)
    {
        let target = self.inputs.preset.target.trim().to_string();
        if target.is_empty()
        {
            self.status = "preset remix needs a game-relative config target".to_string();
            return;
        }
        let overlay = self.inputs.preset.from.trim();
        let overlay_mod = if overlay.is_empty() { None } else { Some(overlay) };
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match diff_profile_preset(PresetProfileDiffRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            overlay_mod,
        })
        {
            Ok(difference) => self.preset_diff_loaded(difference),
            Err(err) => self.record_error(err),
        }
    }
}

