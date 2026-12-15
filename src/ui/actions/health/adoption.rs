//! Adopting the installed game state as a new profile.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{AdoptApply, collect_adopt_report, unix_now, acquire_run_lock, apply_adopt, Activation, ProfileMerge};

impl SanAndreasModUi
{

    /// Show the profile created from installed state.
    pub(in crate::ui::actions) fn show_adopted_profile(&mut self, result: &AdoptApply)
    {
        self.last_error = None;
        self.inputs.profiles.adopt = result.profile.clone();
        self.status = format!(
            "adopted {} folder(s) into profile {} ({} local package(s), {} already present)",
            result.matched.saturating_add(result.local),
            result.profile,
            result.local,
            result.skipped_existing
        );
        self.selected_profile = result.profile.clone();
        self.refresh();

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn refresh_adopt(&mut self)
    {
        match collect_adopt_report(&self.game_root())
        {
            Ok(report) => {
                self.adopt_report = Some(report);
                self.last_error = None;
            }
            Err(err) => {
                self.adopt_report = None;
                self.last_error = Some(err.to_string());
            }
        }
    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn adopt_installed_state(&mut self)
    {
        let game_root = self.game_root();
        let name = self.inputs.profiles.adopt.trim().to_string();
        let name = if name.is_empty() {
            format!("adopted-{}", unix_now())
        } else {
            name
        };
        let activate = self.inputs.adopt_activate;
        let merge = self.inputs.adopt_merge;
        let result = acquire_run_lock(&game_root)
            .and_then(|_lock| apply_adopt(
                &game_root,
                &name,
                if activate
                {
                    Activation::Activate
                }
                else
                {
                    Activation::LeaveInactive
                },
                if merge
                {
                    ProfileMerge::Merge
                }
                else
                {
                    ProfileMerge::RefuseExisting
                },
            ));
        match result
        {
            Ok(result)=> self.show_adopted_profile(&result),
            Err(err) => self.record_error(err),
        }
    }
}
