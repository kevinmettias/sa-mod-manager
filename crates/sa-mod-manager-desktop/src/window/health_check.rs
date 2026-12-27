//! The health check of the open game. It reads many files, so it runs beside
//! the window, and the pages show the last report until the new one is there.

use eframe::egui;
use super::ManagerWindow;
use super::panel_load::PanelLoad;
use crate::prelude::{BootstrapInstallStatus, DoctorReport, collect_bootstrap_installs, collect_doctor_report};

/// Every check answers the same question, so one revision is enough:
/// `look_again` is what makes the next one start.
const REVISION: u64 = 0;

#[derive(Default)]
pub(crate) struct HealthCheck
{
    /// The game folder and the profile the report is about.
    subject: Option<[String; 2]>,
    load: PanelLoad<(DoctorReport, Vec<BootstrapInstallStatus>)>,
    failure: Option<String>,
    /// The loader files that were put into the game folder, by their mod.
    loader_installs: Vec<BootstrapInstallStatus>,
}

impl HealthCheck
{
    pub(crate) fn is_running(&self) -> bool
    {
        return self.load.is_running();
    }

    pub(crate) fn loader_installs(&self) -> &[BootstrapInstallStatus]
    {
        return &self.loader_installs;
    }

    /// Why the last check came to nothing.
    pub(crate) fn failure(&self) -> Option<&str>
    {
        return self.failure.as_deref();
    }

    /// Check again the next time a page shows the health of the game.
    pub(super) fn look_again(&mut self)
    {
        self.load.forget();
    }
}

impl ManagerWindow
{
    /// Look again, whatever was found before.
    pub(crate) fn refresh_doctor(&mut self)
    {
        self.health_check.look_again();
    }

    /// Take in a check that has ended, and start one when the report is missing,
    /// out of date or about another game. Pages that show the health call this.
    pub(crate) fn watch_health(&mut self, context: &egui::Context)
    {
        let subject = [self.inputs.game_root.clone(), self.selected_profile.clone()];
        if self.health_check.subject.as_ref() != Some(&subject)
        {
            self.health_check = HealthCheck { subject: Some(subject), ..HealthCheck::default() };
            self.doctor = None;
        }
        match self.health_check.load.take_finished()
        {
            Some(Ok((report, loader_installs))) =>
            {
                self.doctor = Some(report);
                self.health_check.loader_installs = loader_installs;
                self.health_check.failure = None;
            }
            Some(Err(reason)) =>
            {
                self.doctor = None;
                self.health_check.failure = Some(reason);
            }
            None => {}
        }
        let game_root = self.game_root();
        self.health_check.load.start_if_behind(context, REVISION, move || {
            let report = collect_doctor_report(&game_root).map_err(|error| return error.to_string())?;
            return Ok((report, collect_bootstrap_installs(&game_root)));
        });
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::preferences::UiPreferences;
    use crate::prelude::FixtureValue;
    use crate::test_support::test_fixture_root;
    use std::time::{Duration, Instant};

    fn watch_to_the_end(window: &mut ManagerWindow, context: &egui::Context)
    {
        let started = Instant::now();
        window.watch_health(context);
        while window.health_check.is_running()
        {
            assert!(started.elapsed() < Duration::from_secs(20), "the check never ended");
            std::thread::sleep(Duration::from_millis(2));
            window.watch_health(context);
        }
    }

    #[test]
    fn a_report_goes_with_its_game_and_stays_while_it_is_looked_at_again()
    {
        let context = egui::Context::default();
        let [first, second] = ["health-first", "health-second"].map(|name| {
            let root = test_fixture_root(name);
            std::fs::create_dir_all(&root).fixture("create the game folder");
            return root;
        });
        let mut window = ManagerWindow::new(first, UiPreferences::default());
        watch_to_the_end(&mut window, &context);
        assert!(window.doctor.is_some(), "{:?}", window.health_check.failure());

        window.refresh_doctor();
        window.watch_health(&context);
        assert!(window.health_check.is_running(), "asked for once more");
        assert!(window.doctor.is_some(), "the last report stays until the new one is there");

        window.inputs.game_root = second.display().to_string();
        window.watch_health(&context);
        assert!(window.doctor.is_none(), "what was found in one game is not told of another");
        watch_to_the_end(&mut window, &context);
    }
}
