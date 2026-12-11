
impl SanAndreasModUi
{

    /// Load overwrite/compat badges from the per-profile revision cache, or
    /// recompute them, so the mod list shows badges without a manual content
    /// scan. The full file index stays a separate, explicit scan.
    pub(super) fn refresh_badge_caches(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let Some(revision) = badge_revision(&game_root, &profile) else {
            self.content.overwrite = None;
            self.content.game_compat = None;
            return;
        };
        if let Some(cache) = load_badge_cache(&game_root, &profile, &revision)
        {
            self.content.overwrite = Some(cache.overwrite);
            self.content.game_compat = Some(cache.game_compat);
            return;
        }
        self.content.overwrite = collect_overwrite_states(&game_root, &profile).ok();
        let compat = read_game_version_info(&game_root).ok().flatten().map(|info| {
            let entries =
                super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
            let mods_by_id: BTreeMap<&str, &super::state::ModConfigItem> = self
                .state
                .mods
                .iter()
                .map(|item| (item.config.id.as_str(), item))
                .collect();
            let mut states = BTreeMap::new();
            for entry in entries.iter().filter(|entry| entry.enabled)
            {
                let Some(item) = mods_by_id.get(entry.id.as_str()) else {
                    continue;
                };
                    let evaluate_mod_game_compat_value_2 = evaluate_mod_game_compat(&item.config, &info);
                states.insert(
                    entry.id.clone(),
                    evaluate_mod_game_compat_value_2,
                );
            }
            states
        });
        if let Some(compat) = compat
        {
            self.content.game_compat = Some(compat);
        }
        self.persist_badge_cache();
    }
}

