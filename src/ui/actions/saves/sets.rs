//! Save sets: creating one from the live saves, binding it to a profile and capturing into it.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{SaveSetSummary, SaveSetRevision, SaveRootSource, create_save_set, NewSaveSetSource, set_profile_save_set, capture_save_set, CaptureRequest, CaptureOptions, profile_save_set};

impl SanAndreasModUi
{

    /// Show a save set created from the live saves.
    pub(in crate::ui::actions) fn show_save_set_created(&mut self, created: &SaveSetSummary)
    {
        self.inputs.save.new_set.clear();
        self.status = format!(
            "created save set {} ({} revision(s))",
            created.name, created.revisions
        );
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();

    }
}

impl SanAndreasModUi
{

    /// Show that a profile was bound to a save set.
    pub(in crate::ui::actions) fn show_save_set_bound(&mut self, profile: &str, set: &str)
    {
        self.status = format!("{profile} is bound to save set {set}");
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();

    }
}

impl SanAndreasModUi
{

    /// Show that a profile no longer binds a save set.
    pub(in crate::ui::actions) fn show_save_set_unbound(&mut self, profile: &str)
    {
        self.status = format!("{profile} no longer binds a save set");
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }

    }
}

impl SanAndreasModUi
{

    /// Show a manual capture into the bound save set.
    pub(in crate::ui::actions) fn show_save_set_captured(&mut self, set: &str, captured: &SaveSetRevision)
    {
        self.status = format!(
            "captured {} into save set {set}",
            captured.id
        );
        self.last_error = None;
        self.save_panel.sessions_checked = false;
        self.refresh_save_sessions();

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn create_save_set_from_live(&mut self)
    {
        let name = self.inputs.save.new_set.trim().to_string();
        if name.is_empty()
        {
            self.status = "enter a name for the new save set".to_string();
            return;
        }
        let profile = self.selected_profile.clone();
        let (roots, _adapter) = match self.required_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match create_save_set(
            &self.game_root(),
            &name,
            None,
            NewSaveSetSource::Live(&sources),
        )
        {
            Ok(created)=> self.show_save_set_created(&created),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn bind_save_set(&mut self, set: &str)
    {
        let profile = self.selected_profile.clone();
        match set_profile_save_set(&self.game_root(), &profile, Some(set))
        {
            Ok(())=> self.show_save_set_bound(&profile, set),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn unbind_save_set(&mut self)
    {
        let profile = self.selected_profile.clone();
        match set_profile_save_set(&self.game_root(), &profile, None)
        {
            Ok(())=> self.show_save_set_unbound(&profile),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn capture_bound_save_set(&mut self)
    {
        let Some(set) = self.selected_profile_save_set() else {
            self.status = "the selected profile does not bind a save set".to_string();
            return;
        };
        let profile = self.selected_profile.clone();
        let (roots, _adapter) = match self.required_save_roots_for_ui(&profile)
        {
            Ok(resolved) => resolved,
            Err(err) =>
            {
                self.record_error(err);
                return;
            }
        };
        let sources: Vec<SaveRootSource<'_>> = roots
            .iter()
            .map(|(label, path)| SaveRootSource {
                label: label.as_str(),
                path: path.as_path(),
            })
            .collect();
        match capture_save_set(CaptureRequest {
            game_root: &self.game_root(),
            name: &set,
            roots: &sources,
            reason: "manual capture from the UI",
            source: "live",
            make_active: true,
            options: CaptureOptions::default(),
        })
        {
            Ok(captured)=> self.show_save_set_captured(&set, &captured),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn selected_profile_save_set(&self) -> Option<String>
    {
        return self
            .state
            .selected_profile
            .as_ref()
            .and_then(profile_save_set);
    }
}
