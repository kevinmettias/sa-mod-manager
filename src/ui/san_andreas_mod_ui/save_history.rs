//! How far the player was in each save of the profile's save set, read off the
//! window's thread while the chart of it is open.

use eframe::egui;
use super::BTreeMap;
use super::completion_panel::Checklist;
use super::panel_load::PanelLoad;
use super::save_source::{SavePlace, SaveRequest};
use crate::prelude::PathBuf;
use crate::workspace::{SaveReading, SetProgress, ShownSave, active_environment_root, profile_set_history};
use std::sync::Arc;

/// The saves read so far, by the file that holds each one's content.
type Readings = BTreeMap<PathBuf, Arc<SaveReading>>;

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
pub(in crate::ui) struct HistoryPanelState
{
    /// The user unfolded it. Nothing is read before.
    pub(in crate::ui) is_open: bool,
    /// `None` while nothing was read, and for a profile without a save set.
    pub(in crate::ui) shown: Option<SetProgress>,
    pub(in crate::ui) error: Option<String>,
    readings: Readings,
    asked: Option<Wanted>,
    load: PanelLoad<(Option<SetProgress>, Readings)>,
}

impl HistoryPanelState
{
    pub(in crate::ui) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    /// Drop what was read for another game. The chart stays open.
    pub(super) fn forget(&mut self)
    {
        *self = Self { is_open: self.is_open, ..Self::default() };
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
            match result
            {
                Ok((shown, readings)) => (self.shown, self.readings, self.error) = (shown, readings, None),
                Err(error) => (self.shown, self.error) = (None, Some(error)),
            }
        }
        let Some(checklist) = checklist.filter(|_| return self.is_open && !self.load.is_running()) else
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
            self.readings.clear();
        }
        let place = wanted.shown.clone();
        self.asked = Some(wanted);
        let reading = checklist.reading();
        self.load.forget();
        let mut readings = self.readings.clone();
        let request = request.clone();
        self.load.start_if_behind(context, revision, move || {
            let history = profile_set_history(&request.install_root, request.profile().unwrap_or_default())
                .map_err(|error| return error.to_string())?;
            let Some(history) = history else
            {
                return Ok((None, readings));
            };
            let codec_root = active_environment_root(&request.install_root);
            let in_set = match &place
            {
                SavePlace::InSet(save) => Some(save),
                SavePlace::File(_) => None,
            };
            let shown = ShownSave { in_set, reading: &reading };
            let progress = SetProgress::follow(&history, &request.install_root, shown, |kept| {
                if let Some(known) = readings.get(&kept.listed.content)
                {
                    return Ok(known.clone());
                }
                let read = SaveReading::of(&kept.listed.save, &codec_root).map_err(|error| return error.to_string())?;
                let read = Arc::new(read);
                readings.insert(kept.listed.content.clone(), read.clone());
                return Ok(read);
            });
            return Ok((Some(progress), readings));
        });
    }
}
