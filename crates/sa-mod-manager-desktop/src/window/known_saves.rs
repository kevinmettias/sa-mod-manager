//! What is told of each save of a list, read once and off the window's thread, and only for
//! the saves that are drawn.

use eframe::egui;
use super::BTreeMap;
use super::panel_load::PanelLoad;
use super::save_source::SavePlace;
use crate::workspace::each_of;
use std::cell::RefCell;

/// How many saves are read, side by side, before the ones that are known show.
const READ_AT_ONCE: usize = 8;

pub(super) struct KnownSaves<T>
{
    known: BTreeMap<String, T>,
    /// The saves that a list showed before anything was known of them.
    wanted: RefCell<BTreeMap<String, SavePlace>>,
    asked: Vec<String>,
    load: PanelLoad<BTreeMap<String, T>>,
}

impl<T> Default for KnownSaves<T>
{
    fn default() -> Self
    {
        return Self { known: BTreeMap::new(), wanted: RefCell::default(), asked: Vec::new(), load: PanelLoad::default() };
    }
}

impl<T: Default + Send + 'static> KnownSaves<T>
{
    /// What is known of a save, or `None` until [`Self::read_wanted`] knows it.
    pub(super) fn of(&self, place: &SavePlace, written_unix: u64) -> Option<&T>
    {
        // A game writes over its files, so the time belongs to the save.
        let key = format!("{written_unix} {}", place.describe());
        let known = self.known.get(&key);
        if known.is_none()
        {
            self.wanted.borrow_mut().insert(key, place.clone());
        }
        return known;
    }

    pub(super) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    /// Read what the lists of this frame asked for.
    pub(super) fn read_wanted(&mut self, context: &egui::Context, read: impl Fn(&SavePlace) -> T + Send + Sync + 'static)
    {
        if let Some(result) = self.load.take_finished()
        {
            self.known.extend(result.unwrap_or_default());
            // What stopped the reader is not read again with every frame.
            for key in self.asked.drain(..)
            {
                self.known.entry(key).or_default();
            }
        }
        let mut wanted = self.wanted.take();
        wanted.retain(|key, _| return !self.known.contains_key(key));
        if wanted.is_empty() || self.load.is_running()
        {
            return;
        }
        let wanted: Vec<(String, SavePlace)> = wanted.into_iter().rev().take(READ_AT_ONCE).collect();
        self.asked = wanted.iter().map(|(key, _)| return key.clone()).collect();
        self.load.forget();
        self.load.start_if_behind(context, 0, move || {
            let read = each_of(&wanted, |(_, place)| return read(place));
            return Ok(wanted.into_iter().map(|(key, _)| return key).zip(read).collect());
        });
    }
}
