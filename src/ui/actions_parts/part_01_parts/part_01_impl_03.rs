
impl SanAndreasModUi
{

    /// Add the category if absent, remove it if present, then persist.
    pub(super) fn toggle_mod_category(&mut self, toggle: ModCategoryToggle<'_>)
    {
        let mod_id = toggle.mod_id;
        let category = toggle.category;
        let category = category.trim();
        if category.is_empty()
        {
            return;
        }
        let entry = self.mod_meta.entry(mod_id.to_string()).or_default();
        if let Some(index) = entry
            .categories
            .iter()
            .position(|existing| existing.eq_ignore_ascii_case(category))
        {
            entry.categories.remove(index);
        }
        else
        {
            entry.categories.push(category.to_string());
            entry.categories.sort();
        }
        self.persist_mod_meta();
    }
}

