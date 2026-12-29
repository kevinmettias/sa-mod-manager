//! Which mods of the open profile bring the same files. To know it, every mod is read, so
//! that happens beside the window, and the last answer stays until the new one is there.

use eframe::egui;
use super::ManagerWindow;
use super::panel_load::PanelLoad;
use crate::prelude::{ModConflictReport, collect_mod_conflict_summary};

/// The question is always the same: `look_again` is what makes it be asked anew.
const REVISION: u64 = 0;

#[derive(Default)]
pub(crate) struct SharedFiles
{
    /// The game folder and the profile that the answer is about.
    subject: Option<[String; 2]>,
    load: PanelLoad<ModConflictReport>,
    report: Option<ModConflictReport>,
    failure: Option<String>,
}

impl SharedFiles
{
    pub(crate) fn is_running(&self) -> bool
    {
        return self.load.is_running();
    }

    pub(crate) fn report(&self) -> Option<&ModConflictReport>
    {
        return self.report.as_ref();
    }

    /// Why there is no answer.
    pub(crate) fn failure(&self) -> Option<&str>
    {
        return self.failure.as_deref();
    }

    /// Ask again as soon as somebody looks: the mods or their order are other ones now.
    pub(crate) fn look_again(&mut self)
    {
        self.load.forget();
    }
}

impl ManagerWindow
{
    /// Take in an answer that has come, and ask where there is none yet. The drawer calls
    /// this while it is open.
    pub(crate) fn watch_shared_files(&mut self, context: &egui::Context)
    {
        let subject = [self.inputs.game_root.clone(), self.selected_profile.clone()];
        if self.shared_files.subject.as_ref() != Some(&subject)
        {
            self.shared_files = SharedFiles { subject: Some(subject), ..SharedFiles::default() };
        }
        let files = &mut self.shared_files;
        match files.load.take_finished()
        {
            Some(Ok(report)) => (files.report, files.failure) = (Some(report), None),
            Some(Err(reason)) => (files.report, files.failure) = (None, Some(reason)),
            None => {}
        }
        let (game_root, profile) = (self.game_root(), self.selected_profile.clone());
        self.shared_files.load.start_if_behind(context, REVISION, move || {
            return collect_mod_conflict_summary(&game_root, &profile).map_err(|error| return error.to_string());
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

    #[test]
    fn an_answer_stays_until_the_next_one_and_goes_with_its_profile()
    {
        let context = egui::Context::default();
        let root = test_fixture_root("shared-files");
        std::fs::create_dir_all(&root).fixture("create the game folder");
        crate::workspace::ensure_state(&root).fixture("create the state");
        let mut window = ManagerWindow::new(root.clone(), UiPreferences::default());
        let watch_to_the_end = |window: &mut ManagerWindow| {
            let started = Instant::now();
            window.watch_shared_files(&context);
            while window.shared_files.is_running()
            {
                assert!(started.elapsed() < Duration::from_secs(60), "it never ended");
                std::thread::sleep(Duration::from_millis(2));
                window.watch_shared_files(&context);
            }
        };
        watch_to_the_end(&mut window);
        assert!(window.shared_files.report().is_some_and(|report| return report.pairs.is_empty()), "{:?}", window.shared_files.failure());

        window.shared_files.look_again();
        window.watch_shared_files(&context);
        assert!(window.shared_files.is_running() && window.shared_files.report().is_some(), "the old answer is seen meanwhile");

        window.selected_profile = "another".to_string();
        window.watch_shared_files(&context);
        assert!(window.shared_files.report().is_none(), "of another profile nothing is known yet");
        std::fs::remove_dir_all(&root).fixture("remove the game folder");
    }
}
