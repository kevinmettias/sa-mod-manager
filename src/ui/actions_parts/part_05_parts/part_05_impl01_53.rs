
impl SanAndreasModUi
{

    /// Load one mod's captured rollback versions for the Versions tab.
    pub(super) fn load_mod_versions(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        Self::store_mod_versions(self.mod_info.as_mut(), &game_root, mod_id);
    }

    /// Store the versions list on the open details view while it still shows
    /// `mod_id`; closing or switching the view is not overwritten.
    fn store_mod_versions(details: Option<&mut ModDetailsView>, game_root: &Path, mod_id: &str)
    {
        let Some(details) = details else {
            return;
        };
        if details.id != mod_id
        {
            return;
        }
        details.versions = list_mod_versions(game_root, mod_id).ok();
    }
}

