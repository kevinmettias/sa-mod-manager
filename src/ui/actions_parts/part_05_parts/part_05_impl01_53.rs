
impl SanAndreasModUi
{

    /// Load one mod's captured rollback versions for the Versions tab.
    pub(super) fn load_mod_versions(&mut self, mod_id: &str)
    {
        let versions = list_mod_versions(&self.game_root(), mod_id).ok();
        if let Some(details) = self.mod_info.as_mut()
            && details.id == mod_id
        {
            details.versions = versions;
        }
    }
}

