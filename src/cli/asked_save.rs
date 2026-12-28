//! The save a command reads: the file it names, or the one the active profile
//! goes on from, with the files the game keeps beside it.

use crate::prelude::{AppError, Path, PathBuf, SaveRootLookup, fs};
use crate::workspace::{
    DefaultSave, DefaultSaveOrigin, SavePlace, SavePolicyOverrides, read_active_profile, resolve_default_save, resolve_save_policy,
};
use crate::workspace::package_problems::missing_support_for;
use crate::workspace::save_editing::beside::{read_beside_default_save, read_beside_file};

#[derive(Debug)]
pub(super) struct AskedSave
{
    pub(super) path: PathBuf,
    pub(super) bytes: Vec<u8>,
    /// Where the active profile's save comes from; `None` for a file the
    /// command names.
    origin: Option<DefaultSave>,
}

impl AskedSave
{
    pub(super) fn read(named: Option<&Path>, game_root: &Path) -> Result<Self, AppError>
    {
        let Some(path) = named else
        {
            let mut save = default_save(game_root)?;
            let bytes = std::mem::take(&mut save.bytes);
            return Ok(Self { path: save.path.clone(), bytes, origin: Some(save) });
        };
        let bytes = fs::read(path).map_err(|err| return AppError::Usage(format!("read save file {}: {err}", path.display())))?;
        return Ok(Self { path: path.to_path_buf(), bytes, origin: None });
    }

    /// A file the game keeps beside the saves, of the time of this one.
    pub(super) fn beside(&self, name: &str) -> Result<Option<Vec<u8>>, AppError>
    {
        return match &self.origin
        {
            Some(save) => read_beside_default_save(save, name),
            None => read_beside_file(&self.path, name),
        };
    }

    pub(super) fn place_in_words(&self) -> String
    {
        return self.origin.as_ref().map_or_else(|| return self.path.display().to_string(), DefaultSave::place);
    }

    pub(super) fn into_place(self) -> SavePlace
    {
        return match self.origin.map(|save| return save.origin)
        {
            Some(DefaultSaveOrigin::Vault(save)) => SavePlace::InSet(save),
            Some(DefaultSaveOrigin::LiveSession { .. } | DefaultSaveOrigin::LiveRoot) | None => SavePlace::File(self.path),
        };
    }
}

/// The save that the active profile goes on from.
fn default_save(game_root: &Path) -> Result<DefaultSave, AppError>
{
    return resolve_default_save(game_root)?.ok_or_else(|| return no_save_found(game_root));
}

/// Why the active profile of the game has no save to go on from.
pub(super) fn no_save_found(game_root: &Path) -> AppError
{
    let policy = resolve_save_policy(game_root, &read_active_profile(game_root), &SavePolicyOverrides::default());
    return AppError::Usage(match policy.save_root
    {
        SaveRootLookup::Failed(reason) => reason,
        SaveRootLookup::Found(root) => format!(
            "no save of this game was found in {}; save in the game first, or name a save file",
            root.display()
        ),
        // Without its package nothing is known of the game, and the save folder is not to blame.
        SaveRootLookup::Missing => missing_support_for(game_root)
            .unwrap_or_else(|| return "this game's save folder was not found; name a save file".to_string()),
    });
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::test_support::test_fixture_root;

    #[test]
    fn a_named_save_brings_the_files_of_its_folder()
    {
        let folder = test_fixture_root("asked-save");
        let path = folder.join("slot1.bin");
        fs::write(&path, b"save").expect("write a save");
        fs::write(folder.join("shared.dat"), b"levels").expect("write the file beside it");
        let save = AskedSave::read(Some(&path), &folder).expect("read it");
        assert_eq!(save.bytes, b"save");
        assert_eq!(save.beside("shared.dat").expect("read").as_deref(), Some(b"levels".as_slice()));
        assert_eq!(save.beside("missing.dat").expect("read"), None);
        assert_eq!(save.place_in_words(), path.display().to_string());
        assert!(matches!(save.into_place(), SavePlace::File(file) if file == path));
        assert!(AskedSave::read(Some(&folder.join("none.bin")), &folder).is_err());
    }
}
