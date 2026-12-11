
impl SanAndreasModUi
{

    /// Follow the picker to `profile` after an action that created, copied,
    /// renamed or deleted one, and reload everything profile-scoped for it.
    /// The action's own reload ran under the old selection, which may no
    /// longer exist; without this the UI would hold another profile's mods,
    /// separators and ModLoader overrides under the new name. The action's
    /// status message is kept.
    pub(super) fn select_profile_after_action(&mut self, profile: String)
    {
        self.selected_profile = profile;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    }
}

