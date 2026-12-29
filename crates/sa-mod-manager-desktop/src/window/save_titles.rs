//! What the game calls each save of a list and how far it is.

use eframe::egui;
use super::known_saves::KnownSaves;
use super::save_source::SavePlace;
use crate::capabilities::progress::Campaign;
use crate::prelude::AppError;
use crate::workspace::{SaveReading, active_environment_root};
use std::path::Path;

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

    /// The same in a list of saves. Where the game gives its saves no names, one after the
    /// other has the same percentage, so there it is told how long each was played.
    pub(crate) fn line_among_others(&self) -> Option<String>
    {
        let line = self.line()?;
        let played = self.played.as_ref().filter(|_| return self.name.is_none());
        return Some(played.map_or(line.clone(), |played| return format!("{line}  \u{b7}  {played}")));
    }

    /// The percentage as a share of one, for a bar.
    pub(crate) fn share(&self) -> Option<f32>
    {
        let percent = self.percent.as_ref()?.trim_end_matches('%').parse::<f32>().ok()?;
        return Some((percent / 100.0).clamp(0.0, 1.0));
    }
}

/// The titles read so far. A save whose kind no package reads has an empty one.
#[derive(Default)]
pub(crate) struct SaveTitles
{
    saves: KnownSaves<SaveTitle>,
}

impl SaveTitles
{
    /// The title of a save, or `None` until [`Self::read_wanted`] knows it.
    pub(crate) fn of(&self, place: &SavePlace, written_unix: u64) -> Option<&SaveTitle>
    {
        return self.saves.of(place, written_unix);
    }

    /// Whether titles are being read, so that a list still shows names of files.
    pub(crate) fn is_loading(&self) -> bool
    {
        return self.saves.is_loading();
    }

    /// Read what the lists of this frame asked for.
    pub(crate) fn read_wanted(&mut self, context: &egui::Context, install_root: &Path)
    {
        let codec_root = active_environment_root(install_root);
        self.saves.read_wanted(context, move |place| return title_of(&SaveReading::of_known_kind(place, &codec_root)));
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
        let played = |title: SaveTitle| return SaveTitle { played: Some("2 h played".to_string()), ..title }.line_among_others();
        assert_eq!(played(title(None, Some("50%"))).as_deref(), Some("50%  \u{b7}  2 h played"), "many saves are at 50%");
        assert_eq!(played(title(Some("Big Smoke"), Some("1.6%"))).as_deref(), Some("Big Smoke  \u{b7}  1.6%"));
        assert_eq!(played(title(None, None)), None, "the list has the name of the file or the time");
        assert_eq!(title(None, Some("25%")).share(), Some(0.25));
        assert_eq!((title(None, Some("half")).share(), title(None, None).share()), (None, None));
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
        assert!(!titles.is_loading(), "nothing is left to read");
        assert_eq!(titles.of(&place, 2), None, "the game wrote a new save over it");
    }
}
