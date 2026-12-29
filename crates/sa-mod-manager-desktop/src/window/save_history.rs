//! How far the player was in each save the profile had, read off the
//! window's thread while the chart of it is open.

use eframe::egui;
use super::completion_panel::Checklist;
use super::panel_load::PanelLoad;
use super::save_source::{SavePlace, SaveRequest};
use crate::workspace::{HistoryProgress, HistoryReadings, ShownSave, active_environment_root, play_history};

/// What a read answers: the state of the saves, and the save whose story is told.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Wanted
{
    revision: u64,
    shown: SavePlace,
    /// The content of the package that reads the saves.
    package: Option<String>,
}

#[derive(Default)]
pub(crate) struct HistoryPanelState
{
    /// The chart is drawn. Nothing is read before.
    pub(crate) is_open: bool,
    /// Somebody asked what the times of playing brought, which takes the same saves.
    pub(crate) is_wanted: bool,
    /// Grows with each reading that is done.
    pub(crate) reading: u64,
    /// The user unfolded it or folded it in; else the page decides by its room.
    pub(crate) chosen: Option<bool>,
    /// `None` while nothing was read, and for a profile without any save.
    pub(crate) shown: Option<HistoryProgress>,
    pub(crate) error: Option<String>,
    /// The saves that were read so far.
    readings: HistoryReadings,
    asked: Option<Wanted>,
    load: PanelLoad<(Option<HistoryProgress>, HistoryReadings)>,
}

impl HistoryPanelState
{
    pub(crate) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    /// Drop what was read for another game. The chart stays as it is.
    pub(super) fn forget(&mut self)
    {
        *self = Self { is_open: self.is_open, is_wanted: self.is_wanted, chosen: self.chosen, reading: self.reading.wrapping_add(1), ..Self::default() };
    }

    /// Read the saves that came since the last look. `revision` grows when a
    /// save, the save set or the profile changed.
    pub(super) fn follow(
        &mut self,
        context: &egui::Context,
        checklist: Option<&Checklist>,
        request: &SaveRequest,
        revision: u64,
    )
    {
        if let Some(result) = self.load.take_finished()
        {
            self.reading = self.reading.wrapping_add(1);
            match result
            {
                Ok((shown, readings)) => (self.shown, self.readings, self.error) = (shown, readings, None),
                Err(error) => (self.shown, self.error) = (None, Some(error)),
            }
        }
        let Some(checklist) = checklist.filter(|_| return (self.is_open || self.is_wanted) && !self.load.is_running()) else
        {
            return;
        };
        let wanted = Wanted {
            revision,
            shown: checklist.save.place.clone(),
            package: checklist.report.package.as_ref().map(|package| return package.content_identity.clone()),
        };
        if self.asked.as_ref() == Some(&wanted)
        {
            return;
        }
        if self.asked.as_ref().is_some_and(|asked| return asked.package != wanted.package)
        {
            self.readings = HistoryReadings::default();
        }
        let place = wanted.shown.clone();
        self.asked = Some(wanted);
        let reading = checklist.reading();
        self.load.forget();
        let mut readings = self.readings.clone();
        let request = request.clone();
        self.load.start_if_behind(context, revision, move || {
            let history = play_history(&request.install_root, request.profile().unwrap_or_default())
                .map_err(|error| return error.to_string())?;
            let Some(history) = history else
            {
                return Ok((None, readings));
            };
            let codec_root = active_environment_root(&request.install_root);
            let shown = ShownSave { place: Some(&place), reading: &reading };
            readings.follow(&history, &codec_root);
            let progress = HistoryProgress::follow(&history, shown, |kept| return readings.of(kept));
            return Ok((Some(progress), readings));
        });
    }
}
