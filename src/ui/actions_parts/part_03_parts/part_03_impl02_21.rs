
impl SanAndreasModUi
{

    /// Remove every patch operation for one target (the target stays in the
    /// editor so another operation can be added to it).
    pub(super) fn remove_profile_patches_for_target(&mut self, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_profile_patches(&game_root, &profile, Some(target))
        {
            Ok(removed) => self.profile_patches_removed(&profile, target, removed),
            Err(err) => self.record_error(err),
        }
    }
}

