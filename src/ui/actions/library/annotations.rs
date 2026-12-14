//! A mod's user annotations: color label, categories, presentation overrides and note.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{set_mod_display_override, ModDisplayOverride, state_directory, write_mod_meta};

pub(in crate::ui) struct ModCategoryToggle<'a>
{
    pub(in crate::ui) mod_id: &'a str,
    pub(in crate::ui) category: &'a str,
}

impl SanAndreasModUi
{

    /// Set (or clear, with `None`) a mod's color label and persist.
    pub(in crate::ui) fn set_mod_color(&mut self, mod_id: &str, color: Option<String>)
    {
        self.mod_meta.entry(mod_id.to_string()).or_default().color = color;
        self.persist_mod_meta();
    }
}

impl SanAndreasModUi
{

    /// Add the category if absent, remove it if present, then persist.
    pub(in crate::ui) fn toggle_mod_category(&mut self, toggle: ModCategoryToggle<'_>)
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

impl SanAndreasModUi
{

    /// Persist the Overview tab's name/summary/description overrides. Empty
    /// fields fall back to the provider/local metadata.
    pub(in crate::ui) fn set_mod_presentation(
        &mut self,
        mod_id: &str,
        display_name: String,
        summary: String,
        description: String,
    )
    {
        match set_mod_display_override(
            &self.game_root(),
            mod_id,
            ModDisplayOverride {
                display_name: Some(display_name.as_str()),
                author: None,
                summary: Some(summary.as_str()),
                description: Some(description.as_str()),
                thumbnail: None,
                clear: false,
            },
        )
        {
            Ok(()) =>
            {
                self.status = format!("updated presentation for {mod_id}");
                if let Err(err) = self.reload_state()
                {
                    self.record_error(err);
                }
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn set_mod_note(&mut self, mod_id: &str, note: String)
    {
        self.mod_meta.entry(mod_id.to_string()).or_default().note = note;
        self.persist_mod_meta();
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui::actions) fn persist_mod_meta(&mut self)
    {
        let state_root = state_directory(&self.game_root());
        if let Err(err) = write_mod_meta(&state_root, &self.mod_meta)
        {
            self.record_error(err);
        }
    }
}
