//! Display names for mods and profiles, merged from user overrides and provider metadata.

use super::{EffectiveDisplay, effective_display, state_directory, profile_label, humanize_mod_name};
use super::SanAndreasModUi;

impl SanAndreasModUi
{
    /// The merged name/summary/description/image for a mod, using the user
    /// overrides already loaded in `mod_meta` and the provider cache.
    pub(in crate::ui) fn mod_display(&self, mod_id: &str) -> EffectiveDisplay
    {
        let Some(item) = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == mod_id)
        else
        {
            return EffectiveDisplay::default();
        };
        return effective_display(
            &state_directory(&self.game_root()),
            &item.config,
            self.display_records.get(mod_id),
            self.mod_meta.get(mod_id),
        );
    }

    pub(in crate::ui) fn profile_label(&self, profile: &str) -> String
    {
        if let Some(selected) = self
            .state
            .selected_profile
            .as_ref()
            .filter(|selected| selected.name == profile)
        {
            return profile_label(selected);
        }
        return self
            .state
            .profile_displays
            .get(profile)
            .and_then(|display| display.title.as_deref())
            .map(str::trim)
            .filter(|title| !title.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| humanize_mod_name(profile));
    }

    /// The owner's profile title, with the stable id in parentheses when the
    /// two differ, so the picker reads as the actual profile name while still
    /// naming the id on disk.
    pub(in crate::ui) fn profile_choice_label(&self, profile: &str) -> String
    {
        let label = self.profile_label(profile);
        let label = label.trim();
        if label.is_empty() || label.eq_ignore_ascii_case(profile)
        {
            return profile.to_string();
        }

        return format!("{label} ({profile})");
    }

    pub(in crate::ui) fn profile_description(&self, profile: &str) -> Option<&str>
    {
        return self
            .state
            .profile_displays
            .get(profile)
            .and_then(|display| display.description.as_deref())
            .map(str::trim)
            .filter(|description| !description.is_empty());
    }
}
