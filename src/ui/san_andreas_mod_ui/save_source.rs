//! The one choice of save the Completion and Map panels read: the newest save
//! of the open game and profile, or one the user picked.

use super::{Path, PathBuf, fs};
use crate::cli::saves::beside::{read_beside_default_save, read_beside_file};
use crate::prelude::{AppError, SaveRootLookup};
use crate::workspace::{
    DefaultSave, DefaultSaveOrigin, SavePolicyOverrides, read_active_profile, resolve_profile_default_save,
    resolve_save_policy,
};

/// Which save the panels show. `revision` grows whenever a panel that already
/// read the save has to read it again.
#[derive(Default)]
pub(in crate::ui) struct SaveSource
{
    picked: Option<PathBuf>,
    revision: u64,
    opened_for: Option<(PathBuf, String)>,
}

impl SaveSource
{
    /// Follow the newest save again after the window moved to another game
    /// folder or profile: a save picked for the old one says nothing here.
    /// Returns whether it moved.
    pub(in crate::ui) fn open_for(&mut self, game_root: &Path, profile: &str) -> bool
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
        self.read_again();
        return true;
    }

    pub(in crate::ui) fn pick(&mut self, save: PathBuf)
    {
        self.picked = Some(save);
        self.read_again();
    }

    pub(in crate::ui) fn follow_newest(&mut self)
    {
        self.picked = None;
        self.read_again();
    }

    pub(in crate::ui) fn read_again(&mut self)
    {
        self.revision = self.revision.wrapping_add(1);
    }

    pub(in crate::ui) fn picked(&self) -> Option<&Path>
    {
        return self.picked.as_deref();
    }

    pub(in crate::ui) fn revision(&self) -> u64
    {
        return self.revision;
    }

    /// What a worker thread needs to read the chosen save.
    pub(in crate::ui) fn request(&self, install_root: &Path) -> SaveRequest
    {
        return SaveRequest {
            install_root: install_root.to_path_buf(),
            profile: self.opened_for.as_ref().map(|(_, profile)| return profile.clone()),
            picked: self.picked.clone(),
        };
    }

    /// The same without the user's pick: the save the panels follow.
    pub(in crate::ui) fn newest(&self, install_root: &Path) -> SaveRequest
    {
        return SaveRequest {
            picked: None,
            ..self.request(install_root)
        };
    }
}

/// The save to read, resolved only when it is read: the newest save may have
/// changed since the request was made.
pub(in crate::ui) struct SaveRequest
{
    pub(in crate::ui) install_root: PathBuf,
    /// The profile the window shows; the active one before it shows any.
    profile: Option<String>,
    picked: Option<PathBuf>,
}

/// One save as read from disk or from the profile's save set.
pub(in crate::ui) struct OpenedSave
{
    pub(in crate::ui) label: SaveLabel,
    pub(in crate::ui) bytes: Vec<u8>,
    /// The default save this is; `None` for a save picked by hand.
    default: Option<DefaultSave>,
}

impl OpenedSave
{
    /// A file the game keeps beside the save, from the same place: the save
    /// set revision for a default save, the folder for a picked one.
    pub(in crate::ui) fn read_beside(&self, install_root: &Path, name: &str) -> Result<Option<Vec<u8>>, AppError>
    {
        return match &self.default
        {
            Some(save) => read_beside_default_save(install_root, save, name),
            None => read_beside_file(&self.label.path, name),
        };
    }
}

/// Which save a panel shows and why that one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui) struct SaveLabel
{
    pub(in crate::ui) path: PathBuf,
    pub(in crate::ui) origin: String,
    /// The user chose this file; it is not the save the panels would follow.
    pub(in crate::ui) is_picked: bool,
}

impl SaveLabel
{
    pub(in crate::ui) fn file_name(&self) -> String
    {
        return self
            .path
            .file_name()
            .map_or_else(|| return self.path.display().to_string(), |name| return name.to_string_lossy().into_owned());
    }
}

impl SaveRequest
{
    pub(in crate::ui) fn read(&self) -> Result<OpenedSave, String>
    {
        if let Some(path) = &self.picked
        {
            let bytes = fs::read(path)
                .map_err(|err| return format!("The save {} cannot be read: {err}", path.display()))?;
            return Ok(OpenedSave {
                label: SaveLabel {
                    path: path.clone(),
                    origin: "picked by hand".to_string(),
                    is_picked: true,
                },
                bytes,
                default: None,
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
                path: save.path.clone(),
                origin,
                is_picked: false,
            },
            bytes: save.bytes.clone(),
            default: Some(save),
        });
    }
}

fn origin_text(origin: &DefaultSaveOrigin, profile: &str) -> String
{
    return match origin
    {
        DefaultSaveOrigin::LiveSession { profile: played } if played == profile =>
        {
            "newest save of the running game session".to_string()
        }
        DefaultSaveOrigin::LiveSession { profile: played } =>
        {
            format!("newest save in the game's save folder, where profile `{played}` is being played")
        }
        DefaultSaveOrigin::Vault { set, revision } =>
        {
            format!("newest save of the profile's save set `{set}`, revision {revision}")
        }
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
        SaveRootLookup::Missing => "This game's save folder was not found. Set it on the Saves tab under \
                 \"Backup policy and save folder\", or pick a save file."
            .to_string(),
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
        assert_eq!(source.picked(), Some(Path::new("X:/saves/one")));

        assert!(source.open_for(Path::new("X:/second"), "default"));
        assert_eq!(source.picked(), None);
        assert_ne!(source.revision(), picked);

        source.pick(PathBuf::from("X:/saves/two"));
        assert!(source.open_for(Path::new("X:/second"), "other"), "another profile has its own saves");
        assert_eq!(source.picked(), None);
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
