
impl SanAndreasModUi
{

    /// Rebuild only the update badges from the last `update check` cache.
    pub(super) fn refresh_update_badges(&mut self)
    {
        let entries =
            super::widgets::selected_profile_entries(&self.state, &self.selected_profile);
        let cache = read_update_cache(&self.game_root());
        let mut badges = BTreeMap::new();
        for entry in entries.iter().filter(|entry| entry.enabled)
        {
            let Some(item) = self
                .state
                .mods
                .iter()
                .find(|item| item.config.id == entry.id)
            else
            {
                continue;
            };
            let own = cache
                .get(&entry.id)
                .filter(|item| item.status == "update-available");
            let dependencies: Vec<String> = required_dependency_ids(&item.config)
                .into_iter()
                .filter(|dependency| {
                    cache
                        .get(dependency)
                        .map(|item| item.status == "update-available")
                        .unwrap_or(false)
                })
                .collect();
            if own.is_some() || !dependencies.is_empty()
            {
                badges.insert(
                    entry.id.clone(),
                    UiUpdateBadge {
                        own: own.is_some(),
                        latest: own.map(|item| item.latest_version.clone()),
                        dependencies,
                    },
                );
            }
        }
        self.content.updates = Some(badges);
    }
}

