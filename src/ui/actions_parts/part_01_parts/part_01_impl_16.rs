
impl SanAndreasModUi
{

    /// Store the current badge maps against the profile revision.
    pub(super) fn persist_badge_cache(&self)
    {
        let game_root = self.game_root();
        let (Some(overwrite), Some(compat)) =
            (&self.content.overwrite, &self.content.game_compat)
        else
        {
            return;
        };
        let Some(revision) = badge_revision(&game_root, &self.selected_profile) else {
            return;
        };
        let cache = BadgeCacheFile {
            version: 1,
            revision,
            computed_unix: unix_now(),
            overwrite: overwrite.clone(),
            game_compat: compat.clone(),
        };
        if let Err(err) = store_badge_cache(&game_root, &self.selected_profile, &cache)
        {
            log_warn!("could not store the badge cache: {err}");
        }
    }
}

