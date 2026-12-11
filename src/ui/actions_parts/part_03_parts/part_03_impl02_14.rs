
impl SanAndreasModUi
{

    fn mix_preset_selectors(&mut self, selectors: &[String])
    {
        let target = self.inputs.preset.target.trim().to_string();
        let overlay = self.inputs.preset.from.trim().to_string();
        let missing_input = target.is_empty() || overlay.is_empty();
        if missing_input
        {
            self.status = "preset remix needs a target and a losing provider".to_string();
            return;
        }
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match mix_profile_preset(MixProfilePresetRequest {
            game_root: &game_root,
            profile: &profile,
            target: &target,
            overlay_mod: Some(&overlay),
            selectors,
            dry_run: false,
        })
        {
            Ok(mix) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: recorded {} setting(s) from {} in {}",
                    mix.operations, mix.overlay_mod, mix.target
                );
                self.refresh();
            }
            Err(err) => self.record_error(err),
        }
    }
}

