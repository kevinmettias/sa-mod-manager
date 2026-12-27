//! Choosing which mod provides each shared external-tool step target, and loading the targets a mod's steps write.

use super::super::super::window::ManagerWindow;
use super::{set_step_choice, clear_step_choice, suggest_step_choices, apply_step_suggestions, collect_manual_step_inventory, ManualStepTargetReport, ManualStepTarget};

impl ManagerWindow
{

    /// Record which provider's package to apply for one shared external target,
    /// then reload the list so the decision shows immediately.
    pub(crate) fn choose_step_provider(&mut self, target: &str, provider: &str, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_step_choice(&game_root, &profile, target, provider)
        {
            Ok(choice) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: apply {} for {}",
                    choice.chosen.unwrap_or_default(),
                    choice.target
                );
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Forget the recorded provider for one shared external target.
    pub(crate) fn clear_step_provider(&mut self, target: &str, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_step_choice(&game_root, &profile, target)
        {
            Ok(removed) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: cleared step choice for {removed}");
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Record the load-order-latest provider (what a file copy would keep) for
    /// every undecided shared external-tool target in the profile, the same
    /// decision `step-suggest --apply` writes, then reload the visible steps.
    pub(crate) fn suggest_step_defaults(&mut self, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let recorded = suggest_step_choices(&game_root, &profile).and_then(|report| {
            let recorded = apply_step_suggestions(&game_root, &profile, &report.suggestions)?;
            Ok((report.undecided, recorded))
        });
        match recorded
        {
            Ok((0, _)) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: every shared external-tool target has a decision");
            }
            Ok((undecided, recorded)) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: recorded {recorded} load-order default(s) for {undecided} undecided external-tool target(s)"
                );
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Load every game file this mod's external steps declare they write (the
    /// Steps tab's "External-tool writes" action), including targets only this
    /// mod writes. One profile-wide manifest scan per request, never per frame.
    pub(crate) fn load_step_targets(&mut self, mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_manual_step_inventory(&game_root, &profile)
        {
            Ok(report) => self.step_targets_loaded(mod_id, report),
            Err(err) => self.record_error(err),
        }
    }
}

impl ManagerWindow
{

    /// Keep the profile's external-tool targets that involve this mod.
    pub(in crate::actions) fn step_targets_loaded(&mut self, mod_id: &str, report: ManualStepTargetReport)
    {
        let written: Vec<ManualStepTarget> = report
            .targets
            .into_iter()
            .filter(|target| target.providers.iter().any(|provider| provider == mod_id))
            .collect();
        self.last_error = None;
        self.status = format!(
            "{} declared external-tool target(s) for {mod_id}",
            written.len()
        );
        if let Some(details) = self.mod_info.as_mut()
        {
            details.step_targets = Some(written);
        }
    }
}
