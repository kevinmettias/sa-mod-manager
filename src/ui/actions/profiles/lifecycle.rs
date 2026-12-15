//! Creating, copying, renaming, activating and deleting profiles, and the display name and name-normalization notes they carry.

use crate::workspace::{ProfileCopyRequest, ProfileRenameRequest};
use super::super::super::san_andreas_mod_ui::{
    ConfirmAction, PendingConfirm, SanAndreasModUi,
};
use super::{safe_profile_name, create_profile, set_active_profile, set_profile_display, copy_profile, rename_profile, delete_profile, set_profile_variant};

/// A clashing package name is first suffixed with two; diff and candidate
/// lists are capped for display.
pub(in crate::ui::actions) const FIRST_SUFFIX: usize = 2;

impl SanAndreasModUi
{

    pub(in crate::ui) fn create_profile(&mut self)
    {
        let name = self.inputs.profiles.new.trim().to_string();
        if name.is_empty()
        {
            self.status = "profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&name);
        let profile_name = result.name;
        let note = result.note;
        self.run_action("created profile", |game_root| {
            create_profile(game_root, &profile_name)
        });
        // Only follow the picker to the new profile when it was actually created.
        if self.last_error.is_none()
        {
            self.select_profile_after_action(profile_name);
        }
        self.inputs.profiles.new.clear();
        self.note_name_normalization(note);
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn set_active_selected_profile(&mut self)
    {
        let profile = self.selected_profile.to_owned();
        self.run_action("set active profile", |game_root| {
            set_active_profile(game_root, &profile)
        });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn save_profile_display(&mut self)
    {
        let profile = self.selected_profile.clone();
        let title = self.profile_panel.title_edit.clone();
        let description = self.profile_panel.description_edit.clone();
        match set_profile_display(
            &self.game_root(),
            &profile,
            Some(title.as_str()),
            Some(description.as_str()),
        )
        {
            Ok(()) =>
            {
                self.status = format!("updated profile title for {profile}");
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

    pub(in crate::ui) fn copy_selected_profile(&mut self)
    {
        if self.inputs.profiles.copy.trim().is_empty()
        {
            self.status = "destination profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&self.inputs.profiles.copy);
        let dest = result.name;
        let note = result.note;
        let source = self.selected_profile.to_owned();
        let target = dest.clone();
        self.run_action("copied profile", |game_root| {
            copy_profile(game_root, ProfileCopyRequest { source_name: &source, dest_name: &target })
        });
        if self.last_error.is_none()
        {
            self.select_profile_after_action(dest);
        }
        self.inputs.profiles.copy.clear();
        self.note_name_normalization(note);
    }
}

impl SanAndreasModUi
{

    /// Show a created profile and select it.
    pub(in crate::ui::actions) fn show_profile_created(&mut self, name: String, variant_id: &str)
    {
        self.last_error = None;
        self.status = format!("created profile {name} bound to variant {variant_id}");
        self.inputs.profiles.new.clear();
        self.inputs.variant = variant_id.to_string();
        self.selected_profile = name;
        self.refresh();

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn rename_selected_profile(&mut self)
    {        if self.inputs.profiles.rename.trim().is_empty()
        {
            self.status = "new profile name is required".to_string();
            return;
        }
        let result = safe_profile_name(&self.inputs.profiles.rename);
        let new_name = result.name;
        let note = result.note;
        let old = self.selected_profile.to_owned();
        let target = new_name.clone();
        self.run_action("renamed profile", |game_root| {
            rename_profile(game_root, ProfileRenameRequest { old_name: &old, new_name: &target })
        });
        if self.last_error.is_none()
        {
            self.select_profile_after_action(new_name);
        }
        self.inputs.profiles.rename.clear();
        self.note_name_normalization(note);
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn request_delete_profile(&mut self)
    {
        let profile = self.selected_profile.to_owned();
        self.request_confirm(PendingConfirm { title: "Delete profile".to_string(), message: format!("Delete profile `{profile}`? This is not undoable."), confirm_label: "Delete".to_string(), action: ConfirmAction::DeleteProfile(profile) });
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn delete_selected_profile(&mut self, name: &str)
    {
        let name = name.to_string();
        self.run_action("deleted profile", |game_root| {
            delete_profile(game_root, &name)
        });
        // Fall back to `default` only if the delete actually happened.
        if self.last_error.is_none()
        {
            self.select_profile_after_action("default".to_string());
        }
    }
}

impl SanAndreasModUi
{

    /// Surface a profile-name normalization note in the status bar, but only on a
    /// successful action so it never masks an error banner.
    pub(in crate::ui::actions) fn note_name_normalization(&mut self, note: Option<String>)
    {
        if let (Some(note), None) = (note, &self.last_error)
        {
            self.status = format!("{}; {note}", self.status);
        }
    }
}

impl SanAndreasModUi
{

    /// Create a profile already bound to a launch variant (for example `eflc`).
    /// The name comes from the New profile box, or the variant id, with a
    /// numeric suffix when taken. The variant is also selected for this session.
    pub(in crate::ui) fn create_profile_for_variant(&mut self, variant_id: &str)
    {
        let requested = {
            let typed = self.inputs.profiles.new.trim();
            if typed.is_empty()
            {
                variant_id.to_string()
            }
            else
            {
                typed.to_string()
            }
        };
        let base = safe_profile_name(&requested).name;
        let mut name = base.clone();
        let mut suffix = FIRST_SUFFIX;
        while self
            .state
            .profiles
            .iter()
            .any(|existing| existing == &name)
        {
            name = format!("{base}-{suffix}");
            suffix = suffix.saturating_add(1);
        }
        let game_root = self.game_root();
        let result = create_profile(&game_root, &name).and_then(|()| {
            set_profile_variant(&game_root, &name, Some(variant_id.to_string()))
        });
        match result
        {
            Ok(())=> self.show_profile_created(name, variant_id),
            Err(err) => self.record_error(err),
        }
    }
}
