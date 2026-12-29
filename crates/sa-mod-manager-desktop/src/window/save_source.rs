//! The one choice of save the Completion and Map panels read: the newest save
//! of the open game and profile, or one the user picked.

use super::{Path, PathBuf};
use crate::capabilities::world_map::LiveCounts;
use crate::prelude::{AppError, SaveRootLookup};
pub(crate) use crate::workspace::SavePlace;
use crate::workspace::package_problems::missing_support_for;
use crate::workspace::{
    DefaultSave, DefaultSaveOrigin, SavePolicyOverrides, read_active_profile, resolve_profile_default_save,
    resolve_save_policy,
};
use std::sync::Arc;

/// Which save the panels show. `revision` grows whenever a panel that already
/// read the save has to read it again.
#[derive(Default)]
pub(crate) struct SaveSource
{
    picked: Option<SavePlace>,
    /// When the picked file was written; `None` where only a save set knows it.
    picked_unix: Option<u64>,
    revision: u64,
    opened_for: Option<(PathBuf, String)>,
    /// What the running game has counted since its newest save.
    counts: Option<Arc<LiveCounts>>,
}

impl SaveSource
{
    /// Have the panels say how the running game stands, or its save alone without one. They
    /// read the save again when that is something else than before.
    pub(crate) fn count_along(&mut self, counts: Option<Arc<LiveCounts>>)
    {
        if self.counts != counts
        {
            self.counts = counts;
            if self.picked.is_none()
            {
                self.read_again();
            }
        }
    }

    /// Whether the panels read the saves of this game folder.
    pub(crate) fn is_open_for(&self, game_root: &Path) -> bool
    {
        return self.opened_for.as_ref().is_some_and(|(root, _)| return root == game_root);
    }

    /// The game folder and the profile whose saves the panels read.
    pub(crate) fn opened_for(&self) -> Option<&(PathBuf, String)>
    {
        return self.opened_for.as_ref();
    }

    /// Follow the newest save again after the window moved to another game
    /// folder or profile: a save picked for the old one says nothing here.
    /// Returns whether it moved.
    pub(crate) fn open_for(&mut self, game_root: &Path, profile: &str) -> bool
    {
        if self
            .opened_for
            .as_ref()
            .is_some_and(|(root, name)| return root == game_root && name == profile)
        {
            return false;
        }
        self.opened_for = Some((game_root.to_path_buf(), profile.to_string()));
        self.picked = None;
        self.counts = None;
        self.read_again();
        return true;
    }

    pub(crate) fn pick(&mut self, save: impl Into<SavePlace>)
    {
        self.picked = Some(save.into());
        self.read_again();
    }

    pub(crate) fn follow_newest(&mut self)
    {
        self.picked = None;
        self.read_again();
    }

    pub(crate) fn read_again(&mut self)
    {
        self.revision = self.revision.wrapping_add(1);
        self.picked_unix = self.picked.as_ref().and_then(SavePlace::file_written_unix);
    }

    pub(crate) fn picked(&self) -> Option<&SavePlace>
    {
        return self.picked.as_ref();
    }

    /// When the save at this place was written, if it is the picked one and a file.
    pub(crate) fn written_unix(&self, place: &SavePlace) -> Option<u64>
    {
        return self.picked_unix.filter(|_| return self.picked.as_ref() == Some(place));
    }

    /// Whether this is the save that was asked for. Another one stays on the pages
    /// while the chosen one is read, and where it cannot be read.
    pub(crate) fn is_chosen(&self, save: &SaveLabel) -> bool
    {
        return self.picked.as_ref().map_or(!save.is_picked, |place| return *place == save.place);
    }

    pub(crate) fn revision(&self) -> u64
    {
        return self.revision;
    }

    /// What a worker thread needs to read the chosen save.
    pub(crate) fn request(&self, install_root: &Path) -> SaveRequest
    {
        return SaveRequest {
            install_root: install_root.to_path_buf(),
            profile: self.opened_for.as_ref().map(|(_, profile)| return profile.clone()),
            picked: self.picked.clone(),
            // A save that somebody picked is looked at as it is.
            counts: self.counts.clone().filter(|_| return self.picked.is_none()),
        };
    }

    /// The same without the user's pick: the save the panels follow.
    pub(crate) fn newest(&self, install_root: &Path) -> SaveRequest
    {
        return SaveRequest {
            picked: None,
            ..self.request(install_root)
        };
    }
}

/// The save to read, resolved only when it is read: the newest save may have
/// changed since the request was made.
#[derive(Clone)]
pub(crate) struct SaveRequest
{
    pub(crate) install_root: PathBuf,
    /// The profile the window shows; the active one before it shows any.
    profile: Option<String>,
    picked: Option<SavePlace>,
    counts: Option<Arc<LiveCounts>>,
}

/// One save as read from disk or from the profile's save set.
pub(crate) struct OpenedSave
{
    pub(crate) label: SaveLabel,
    pub(crate) bytes: Vec<u8>,
}

impl OpenedSave
{
    /// A file the game keeps beside the save, from the same place: the save
    /// set revision for a default save, the folder for a picked one.
    pub(crate) fn read_beside(&self, name: &str) -> Result<Option<Vec<u8>>, AppError>
    {
        return self.label.place.read_beside(name);
    }
}

/// Which save a panel shows and why that one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SaveLabel
{
    /// Where it was read from.
    pub(crate) place: SavePlace,
    /// The path it is shown under: for a save of a save set, where it lies
    /// while the set is played.
    pub(crate) path: PathBuf,
    pub(crate) origin: String,
    /// The user chose this file; it is not the save the panels would follow.
    pub(crate) is_picked: bool,
    /// Why what is read from it may be wrong.
    pub(crate) doubt: Option<&'static str>,
}

impl SaveLabel
{
    pub(crate) fn with_doubt(self, doubt: Option<&'static str>) -> Self
    {
        return Self { doubt, ..self };
    }

    pub(crate) fn file_name(&self) -> String
    {
        return self
            .path
            .file_name()
            .map_or_else(|| return self.path.display().to_string(), |name| return name.to_string_lossy().into_owned());
    }
}

impl SaveRequest
{
    pub(crate) fn profile(&self) -> Option<&str>
    {
        return self.profile.as_deref();
    }

    /// What the running game has counted since this save. It plays the active profile, so
    /// it says nothing of the saves of another one.
    pub(crate) fn counts(&self) -> Option<&LiveCounts>
    {
        let is_played = |profile: &String| return *profile == read_active_profile(&self.install_root);
        return self.counts.as_deref().filter(|_| return self.profile.as_ref().is_none_or(is_played));
    }

    pub(crate) fn read(&self) -> Result<OpenedSave, String>
    {
        if let Some(picked) = &self.picked
        {
            let bytes = picked.read().map_err(|err| return err.to_string())?;
            return Ok(OpenedSave {
                label: SaveLabel {
                    place: picked.clone(),
                    path: picked.path(),
                    origin: picked_origin(picked),
                    is_picked: true,
                    doubt: None,
                },
                bytes,
            });
        }
        let active = read_active_profile(&self.install_root);
        let profile = self.profile.as_ref().unwrap_or(&active);
        let save = resolve_profile_default_save(&self.install_root, profile).map_err(|err| return err.to_string())?;
        let Some(save) = save else
        {
            return Err(no_save_found(&self.install_root, profile));
        };
        let mut origin = origin_text(&save.origin, profile);
        if *profile != active
        {
            origin.push_str(&format!("; profile `{profile}`, not the active `{active}`"));
        }
        return Ok(OpenedSave {
            label: SaveLabel {
                place: place_of(&save),
                path: save.path,
                origin,
                is_picked: false,
                doubt: None,
            },
            bytes: save.bytes,
        });
    }
}

fn place_of(save: &DefaultSave) -> SavePlace
{
    return match &save.origin
    {
        DefaultSaveOrigin::Vault(stored) => SavePlace::InSet(stored.clone()),
        DefaultSaveOrigin::LiveSession { .. } | DefaultSaveOrigin::LiveRoot => SavePlace::File(save.path.clone()),
    };
}

fn picked_origin(place: &SavePlace) -> String
{
    return match place
    {
        SavePlace::File(_) => "picked by hand".to_string(),
        SavePlace::InSet(_) => "picked by hand from a save set".to_string(),
    };
}

fn origin_text(origin: &DefaultSaveOrigin, profile: &str) -> String
{
    return match origin
    {
        DefaultSaveOrigin::LiveSession { profile: played, is_cut_off: true } if played == profile =>
        {
            "newest save of the last play, which was cut off".to_string()
        }
        DefaultSaveOrigin::LiveSession { profile: played, .. } if played == profile =>
        {
            "newest save of the running game session".to_string()
        }
        DefaultSaveOrigin::LiveSession { profile: played, is_cut_off: true } =>
        {
            format!("newest save in the game's save folder, where the last play of profile `{played}` was cut off")
        }
        DefaultSaveOrigin::LiveSession { profile: played, .. } =>
        {
            format!("newest save in the game's save folder, where profile `{played}` is being played")
        }
        // The id of the set stands in the hint, with the place of the save.
        DefaultSaveOrigin::Vault(_) => "newest save of this profile".to_string(),
        DefaultSaveOrigin::LiveRoot => "newest save in the game's save folder".to_string(),
    };
}

fn no_save_found(install_root: &Path, profile: &str) -> String
{
    let policy = resolve_save_policy(install_root, profile, &SavePolicyOverrides::default());
    return match policy.save_root
    {
        SaveRootLookup::Failed(reason) => reason,
        SaveRootLookup::Found(root) => format!("No save of this game was found in {}.", root.display()),
        // Without its package nothing is known of the game, and the save folder is not to blame.
        SaveRootLookup::Missing => missing_support_for(install_root).unwrap_or_else(|| {
            return "This game's save folder was not found. Set it on the Saves tab under \
                 \"Backup policy and save folder\", or pick a save file."
                .to_string();
        }),
    };
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_picked_save_is_dropped_when_the_window_moves_to_another_game()
    {
        let mut source = SaveSource::default();
        assert!(source.open_for(Path::new("X:/first"), "default"));
        source.pick(PathBuf::from("X:/saves/one"));
        let picked = source.revision();
        assert!(!source.open_for(Path::new("X:/first"), "default"));
        assert_eq!(source.revision(), picked, "staying on the game reads nothing again");
        assert_eq!(source.picked(), Some(&SavePlace::File(PathBuf::from("X:/saves/one"))));

        assert!(source.open_for(Path::new("X:/second"), "default"));
        assert_eq!(source.picked(), None);
        assert_ne!(source.revision(), picked);

        source.pick(PathBuf::from("X:/saves/two"));
        assert!(source.open_for(Path::new("X:/second"), "other"), "another profile has its own saves");
        assert_eq!(source.picked(), None);
    }

    #[test]
    fn what_the_running_game_counts_goes_to_the_newest_save_alone()
    {
        let (mut source, root) = (SaveSource::default(), Path::new("X:/game"));
        source.open_for(root, &read_active_profile(root));
        let before = source.revision();
        let counts = || return Some(Arc::new(LiveCounts::default()));
        source.count_along(counts());
        assert_ne!(source.revision(), before, "the save is read again with it");
        let before = source.revision();
        source.count_along(counts());
        assert_eq!(source.revision(), before, "nothing new was counted");
        let is_counted = |source: &SaveSource| return source.request(root).counts().is_some();
        assert!(is_counted(&source));
        source.pick(PathBuf::from("X:/saves/one"));
        assert!(!is_counted(&source), "that is an older save, and is looked at as it is");
        source.follow_newest();
        assert!(is_counted(&source));
        source.open_for(root, "another profile");
        source.count_along(counts());
        assert!(!is_counted(&source), "the game plays the active profile, and this is not its save");
        source.open_for(Path::new("X:/other"), &read_active_profile(root));
        assert!(!is_counted(&source), "it was another game");
    }

    #[test]
    fn a_picked_save_that_is_gone_is_refused_by_name()
    {
        let mut source = SaveSource::default();
        source.pick(PathBuf::from("X:/no-such-folder/slot.b"));
        let refused = source.request(Path::new("X:/game")).read();
        let message = refused.err().expect("a missing save is refused");
        assert!(message.contains("slot.b"), "{message}");
    }
}
