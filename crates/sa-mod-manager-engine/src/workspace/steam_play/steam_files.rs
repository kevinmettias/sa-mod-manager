//! Where the Steam client, the account that was used last and the libraries are,
//! and which app the game in a folder is.

use sa_mod_manager_steam::app::{SteamPlaces, read_app};
use sa_mod_manager_steam::pictures::{Picture, read_pictures};
use crate::prelude::{AppError, Path, PathBuf, discover_installs};
use crate::workspace::instances::load_instances;
use crate::workspace::steam::{collect_steam_library_roots, collect_steam_status, steam_client_roots};
use crate::workspace::steam_intercept::active_steam_account;
use super::SteamApp;

pub struct SteamFiles
{
    /// The folder of the client.
    pub(super) client: PathBuf,
    /// The account's folder below `userdata`. It names a person: it is for
    /// finding their files, and no report has it.
    pub(super) account: Option<String>,
    pub(super) libraries: Vec<PathBuf>,
}

impl SteamFiles
{
    /// The Steam client of this computer. Without one, the library that a game
    /// lies in still says what is installed.
    pub fn find(library: Option<PathBuf>) -> Result<Self, AppError>
    {
        let clients = steam_client_roots();
        let client = clients
            .iter()
            .find(|client| return client.join("userdata").is_dir())
            .or_else(|| return clients.iter().find(|client| return client.join("steamapps").is_dir()))
            .cloned()
            .or_else(|| return library.clone())
            .ok_or_else(|| return AppError::Usage("no Steam client was found on this computer".to_string()))?;
        let registered: Vec<PathBuf> = load_instances().into_iter().map(|instance| return PathBuf::from(instance.root)).collect();
        let mut libraries = collect_steam_library_roots(&registered);
        for known in std::iter::once(client.clone()).chain(library)
        {
            if !libraries.contains(&known)
            {
                libraries.push(known);
            }
        }
        return Ok(Self { account: active_steam_account(&client), client, libraries });
    }

    /// The files in these folders, for a test.
    #[cfg(test)]
    pub(super) fn at(client: PathBuf, account: &str, libraries: Vec<PathBuf>) -> Self
    {
        return Self { client, account: Some(account.to_string()), libraries };
    }

    pub(super) fn places(&self) -> SteamPlaces<'_>
    {
        return SteamPlaces { client: &self.client, account: self.account.as_deref(), libraries: &self.libraries };
    }

    pub(super) fn read(&self, app_id: &str) -> SteamApp
    {
        return read_app(app_id, &self.places());
    }

    /// Where the game lies that Steam installed as this app. That can be a
    /// folder in the one that Steam made for it.
    pub(super) fn folder_of_game(&self, app_id: &str) -> Option<PathBuf>
    {
        let installed = self.read(app_id).install?.folder;
        return discover_installs(&[installed]).into_iter().next().map(|game| return PathBuf::from(game.root));
    }
}

/// The number of the app that is installed in a folder, and the library it lies
/// in; nothing for a game that is not from Steam.
pub fn app_of_folder(game_root: &Path) -> Option<(String, PathBuf)>
{
    let status = collect_steam_status(&[(String::new(), game_root.to_path_buf())]).pop()?;
    return status.app_id.zip(status.library.map(PathBuf::from));
}

/// The pictures that Steam's library shows of the game in a folder. They lie in Steam's
/// own folder. None for a game that is not from Steam.
pub fn pictures_of_game(game_root: &Path) -> Vec<Picture>
{
    let Some((app_id, library)) = app_of_folder(game_root) else
    {
        return Vec::new();
    };
    return SteamFiles::find(Some(library)).map(|files| return read_pictures(&files.client, &app_id)).unwrap_or_default();
}

/// The folder of the game that is the app of this number: a registered one, or
/// else the one that Steam installed.
pub fn folder_of_app(app_id: &str) -> Option<PathBuf>
{
    let roots = load_instances().into_iter().map(|instance| return PathBuf::from(instance.root));
    let registered = roots.filter(|root| return root.is_dir()).find(|root| return app_of_folder(root).is_some_and(|(known, _)| return known == app_id));
    return registered.or_else(|| return SteamFiles::find(None).ok()?.folder_of_game(app_id));
}
