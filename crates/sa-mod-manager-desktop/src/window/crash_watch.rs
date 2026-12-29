//! The crashes of the open game that Windows has in its log. It is read beside the
//! window, and tells of a run how it really ended: a game that a launcher started
//! crashes without the manager seeing it.

use eframe::egui;
use super::ManagerWindow;
use super::panel_load::PanelLoad;
use super::telemetry::PlayedRun;
use crate::prelude::log_warn;
use crate::views::moments::lasting;
use crate::workspace::{CrashHistory, KnownCrash, SinceItRanWell, crash_history};
use crate::game_launch::CrashedIn;
use std::sync::Arc;

/// Copying the files of the mods belongs to a run, but not to the time that was measured
/// for it: the game can have ended so much later than that says.
const PREPARED_WITHIN: u64 = 15 * 60;

#[derive(Default)]
pub(crate) struct CrashWatch
{
    /// The game folder and the profile whose mods are looked through.
    subject: Option<[String; 2]>,
    load: PanelLoad<CrashHistory>,
    shown: Arc<CrashHistory>,
}

impl CrashWatch
{
    pub(crate) fn is_running(&self) -> bool
    {
        return self.load.is_running();
    }

    pub(crate) fn shown(&self) -> Arc<CrashHistory>
    {
        return Arc::clone(&self.shown);
    }

    #[cfg(test)]
    pub(crate) fn show(&mut self, history: CrashHistory)
    {
        self.shown = Arc::new(history);
    }
}

/// The crash that ended a run, when `next` is when the following run began.
fn crash_of<'history>(history: &'history CrashHistory, run: &PlayedRun, next: Option<u64>) -> Option<&'history KnownCrash>
{
    let measured = run.created_unix.saturating_add(run.lasted.filter(|_| return !run.is_now)?);
    let latest = measured.saturating_add(PREPARED_WITHIN).min(next.unwrap_or(u64::MAX)).max(measured);
    return history.that_ended(run.created_unix, measured, latest);
}

/// Say of each run that a crash ended that it did. `runs` are in the order of their time.
pub(super) fn tell_crashes(runs: &mut [PlayedRun], history: &CrashHistory)
{
    let next: Vec<Option<u64>> = runs.iter().skip(1).map(|run| return Some(run.created_unix)).chain([None]).collect();
    for (run, next) in runs.iter_mut().zip(next)
    {
        let Some(known) = crash_of(history, run, next) else
        {
            continue;
        };
        run.has_failed = true;
        let length = lasting(known.crash.ran_for_seconds.or(run.lasted).unwrap_or(0));
        run.told = match known.crash.within
        {
            CrashedIn::NoFile => format!("Crashed after {length}"),
            _ => format!("Crashed after {length} in {}", known.crash.module),
        };
    }
}

impl ManagerWindow
{
    /// Know the crashes of the open game. Pages that tell of its runs call this. They are
    /// read again once a run was added, but not while the game is played.
    pub(crate) fn watch_crashes(&mut self, context: &egui::Context)
    {
        let subject = [self.inputs.game_root.clone(), self.selected_profile.clone()];
        if self.crash_watch.subject.as_ref() != Some(&subject)
        {
            let is_same_game = self.crash_watch.subject.as_ref().is_some_and(|[root, _]| return *root == subject[0]);
            // The crashes are those of the game; only whose files they were in is of the profile.
            let shown = if is_same_game { self.crash_watch.shown() } else { Arc::default() };
            self.crash_watch = CrashWatch { subject: Some(subject), shown, ..CrashWatch::default() };
        }
        match self.crash_watch.load.take_finished()
        {
            Some(Ok(history)) => self.crash_watch.shown = Arc::new(history),
            Some(Err(error)) => log_warn!("the crashes of the game could not be read: {error}"),
            None => {}
        }
        if self.is_game_running() || self.inputs.game_root.trim().is_empty()
        {
            return;
        }
        let last = self.runs_on_record().last().map_or(0, |run| return run.created_unix.wrapping_add(run.lasted.unwrap_or(0)));
        let (root, profile) = (self.game_root(), self.selected_profile.clone());
        self.crash_watch.load.start_if_behind(context, last, move || {
            return crash_history(&root, &profile).map_err(|error| return error.to_string());
        });
    }

    /// The crash that ended the last run, whichever profile it was with.
    pub(crate) fn crash_of_last_run(&self) -> Option<KnownCrash>
    {
        let run = self.runs_on_record().pop()?;
        return crash_of(&self.crash_watch.shown, &run, None).cloned();
    }

    /// The last time the game ran well before the crash, from the record of its plays.
    pub(crate) fn since_it_ran_well(&self, known: &KnownCrash) -> Option<SinceItRanWell>
    {
        let game = self.steam.shown.as_ref()?;
        return self.crash_watch.shown.since_it_ran_well(&known.crash, game.history.plays());
    }
}

#[cfg(test)]
pub(crate) mod tests
{
    use super::*;
    use crate::game_launch::{CrashFiles, RecordedCrash};

    const NOON: u64 = 1_790_000_000;

    pub(crate) fn crash_in(within: CrashedIn, module: &str, at_unix: u64) -> KnownCrash
    {
        let crash = RecordedCrash {
            at_unix,
            program: "Skylark.exe".to_string(),
            pid: 7,
            ran_for_seconds: Some(480),
            code: 0xC000_0005,
            module: module.to_string(),
            offset: 0x1B27,
            within,
            files: CrashFiles::default(),
        };
        return KnownCrash { crash, of_mod: None, way: None, known: None };
    }

    fn run(created_unix: u64, lasted: u64) -> PlayedRun
    {
        return PlayedRun {
            created_unix,
            profile: "Main".to_string(),
            lasted: Some(lasted),
            has_failed: false,
            told: "Played".to_string(),
            is_now: false,
        };
    }

    #[test]
    fn a_run_that_a_crash_ended_says_so_whatever_its_program_told()
    {
        let history = CrashHistory { crashes: vec![crash_in(CrashedIn::GameProgram, "Skylark.exe", NOON + 500)] };
        // The files were copied for a while before the game started, which nobody measured.
        let mut runs = [run(NOON - 900, 600), run(NOON, 480), run(NOON + 700, 600)];
        tell_crashes(&mut runs, &history);
        let told: Vec<&str> = runs.iter().map(|run| return run.told.as_str()).collect();
        assert_eq!(told, ["Played", "Crashed after 8 min in Skylark.exe", "Played"]);
        assert!(runs[1].has_failed && !runs[0].has_failed);
    }

    #[test]
    fn a_crash_without_a_file_names_none()
    {
        let history = CrashHistory { crashes: vec![crash_in(CrashedIn::NoFile, "unknown", NOON + 480)] };
        let mut runs = [run(NOON, 480)];
        tell_crashes(&mut runs, &history);
        assert_eq!(runs[0].told, "Crashed after 8 min");
    }
}
