//! What the game calls each save of a list and how far it is, read off the
//! window's thread and only for the saves that are drawn.

use eframe::egui;
use super::BTreeMap;
use super::panel_load::PanelLoad;
use super::save_source::SavePlace;
use crate::capabilities::progress::Campaign;
use crate::prelude::AppError;
use crate::workspace::{SaveReading, active_environment_root};
use std::cell::RefCell;
use std::path::Path;

/// How many saves are read before the ones that are known show.
const READ_AT_ONCE: usize = 4;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SaveTitle
{
    /// Which story it belongs to, in a game that has several.
    pub(crate) campaign: Option<Campaign>,
    /// What the game's own load menu shows, such as the last mission.
    pub(crate) name: Option<String>,
    /// The game's own percentage, with its sign.
    pub(crate) percent: Option<String>,
    /// How long the game was played up to it.
    pub(crate) played: Option<String>,
    /// Why it cannot be read, for a save that was cut off or is damaged.
    pub(crate) unread: Option<String>,
}

impl SaveTitle
{
    /// The name and the percentage on one line, or nothing for a save that has
    /// neither.
    pub(crate) fn line(&self) -> Option<String>
    {
        let parts: Vec<&str> = [&self.name, &self.percent].into_iter().flatten().map(String::as_str).collect();
        return (!parts.is_empty()).then(|| return parts.join("  ·  "));
    }
}

/// The titles read so far. A save whose kind no package reads has an empty one.
#[derive(Default)]
pub(crate) struct SaveTitles
{
    known: BTreeMap<String, SaveTitle>,
    /// The saves a list showed without knowing their titles.
    wanted: RefCell<BTreeMap<String, SavePlace>>,
    asked: Vec<String>,
    load: PanelLoad<BTreeMap<String, SaveTitle>>,
}

impl SaveTitles
{
    /// The title of a save, or `None` until [`Self::read_wanted`] knows it.
    pub(crate) fn of(&self, place: &SavePlace, written_unix: u64) -> Option<&SaveTitle>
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

    /// Whether titles are being read, so that a list still shows names of files.
    pub(crate) fn is_loading(&self) -> bool
    {
        return self.load.is_running();
    }

    /// Read what the lists of this frame asked for.
    pub(crate) fn read_wanted(&mut self, context: &egui::Context, install_root: &Path)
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
        let codec_root = active_environment_root(install_root);
        self.load.forget();
        self.load.start_if_behind(context, 0, move || {
            let titles = wanted.into_iter().map(|(key, place)| {
                return (key, title_of(&SaveReading::of_known_kind(&place, &codec_root)));
            });
            return Ok(titles.collect());
        });
    }
}

fn title_of(read: &Result<Option<SaveReading>, AppError>) -> SaveTitle
{
    return match read
    {
        Ok(None) => SaveTitle::default(),
        Err(error) => SaveTitle { unread: Some(error.to_string()), ..SaveTitle::default() },
        Ok(Some(reading)) => SaveTitle {
            campaign: reading.campaign().cloned(),
            name: reading.save_name().map(str::to_string),
            percent: reading.game_percent_text().map(|percent| return format!("{percent}%")),
            played: reading.played_text().map(|played| return format!("{played} played")),
            unread: None,
        },
    };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    fn title(name: Option<&str>, percent: Option<&str>) -> SaveTitle
    {
        return SaveTitle { name: name.map(str::to_string), percent: percent.map(str::to_string), ..SaveTitle::default() };
    }

    #[test]
    fn a_title_says_what_is_known()
    {
        assert_eq!(title(Some("Big Smoke"), Some("1.6%")).line().as_deref(), Some("Big Smoke  ·  1.6%"));
        assert_eq!(title(None, Some("50%")).line().as_deref(), Some("50%"));
        assert_eq!(title(None, None).line(), None);
    }

    #[test]
    fn a_save_nothing_can_be_read_from_is_asked_for_once()
    {
        let context = egui::Context::default();
        let place = SavePlace::File(PathBuf::from("no such save"));
        let mut titles = SaveTitles::default();
        assert_eq!(titles.of(&place, 1), None);
        titles.read_wanted(&context, Path::new("no such game"));
        let started = Instant::now();
        while titles.of(&place, 1).is_none()
        {
            assert!(started.elapsed() < Duration::from_secs(20), "the reader never answered");
            std::thread::sleep(Duration::from_millis(2));
            titles.read_wanted(&context, Path::new("no such game"));
        }
        let title = titles.of(&place, 1).expect("it was asked for");
        assert!(title.unread.is_some() && title.line().is_none(), "{title:?}");
        titles.read_wanted(&context, Path::new("no such game"));
        assert!(!titles.load.is_running(), "nothing is left to read");
        assert_eq!(titles.of(&place, 2), None, "the game wrote a new save over it");
    }
}
