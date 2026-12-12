
impl SanAndreasModUi
{

    /// Set a ModLoader folder's priority for this profile (0 = disabled in
    /// ModLoader). Persisted to the profile's sidecar; applied to modloader.ini
    /// via [`Self::apply_modloader_priorities`].
    pub(super) fn set_modloader_priority(&mut self, folder: &str, priority: i32)
    {
        // ModLoader matches folder names without case: the new value
        // replaces the folder's old one however it was spelled.
        self.modloader_overrides
            .retain(|existing, _| !existing.eq_ignore_ascii_case(folder));
        self.modloader_overrides
            .insert(folder.to_string(), priority);
        self.persist_modloader_overrides();
    }
}

