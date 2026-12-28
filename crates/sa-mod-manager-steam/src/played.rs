//! What the Steam account did with a game: `localconfig.vdf`, the list of
//! screenshots, and the list of the files in Steam Cloud.

use sa_mod_manager_foundation::app_error::AppError;
use serde::Serialize;
use std::path::{Path, PathBuf};
use crate::client_files;
use crate::install::moment;
use crate::key_values::{self, Table};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Played
{
    /// All of it, in minutes.
    pub minutes: Option<u64>,
    /// In the last two weeks. Steam leaves it out when there was nothing.
    pub minutes_two_weeks: u64,
    /// Played without a connection and not yet counted by Steam.
    pub minutes_offline: u64,
    pub last_played_unix: Option<u64>,
    pub launch_options: Option<String>,
}

/// The files of a game that Steam keeps in its cloud.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CloudState
{
    /// Steam's own word for how the last exchange ended, such as `synchronized`.
    pub last_sync: Option<String>,
    pub files: usize,
    pub bytes: u64,
    /// How much there may be, when Steam's list of apps says.
    pub quota_bytes: Option<u64>,
    /// When the newest of the files was written.
    pub newest_unix: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Screenshot
{
    pub file: PathBuf,
    pub thumbnail: Option<PathBuf>,
    pub taken_unix: Option<u64>,
    pub width: Option<u64>,
    pub height: Option<u64>,
    pub caption: Option<String>,
}

/// The part of `localconfig.vdf` about one app.
pub(crate) struct AccountApp
{
    pub(crate) played: Played,
    pub(crate) last_sync: Option<String>,
}

/// What `localconfig.vdf` in the folder of an account says of one app.
pub(crate) fn read_account_app(account: &Path, app_id: &str) -> Result<Option<AccountApp>, AppError>
{
    let Some(text) = client_files::read_text(&account.join("config").join("localconfig.vdf"))? else
    {
        return Err(AppError::Usage("the account has no localconfig.vdf".to_string()));
    };
    let config = key_values::read_text(&text)?;
    let path = ["UserLocalConfigStore", "Software", "Valve", "Steam", "apps", app_id];
    return Ok(config.at(&path).map(|app| {
        return AccountApp {
            played: Played {
                minutes: app.number("Playtime"),
                minutes_two_weeks: app.number("Playtime2wks").unwrap_or_default(),
                minutes_offline: app.number("PlaytimeDisconnected").unwrap_or_default(),
                last_played_unix: moment(app, "LastPlayed"),
                launch_options: app.text("LaunchOptions").map(str::to_string),
            },
            last_sync: app.table("cloud").and_then(|cloud| return cloud.text("last_sync_state")).map(str::to_string),
        };
    }));
}

/// The files of the app in Steam Cloud, by `remotecache.vdf`.
pub(crate) fn read_cloud(account: &Path, app_id: &str) -> Result<Option<CloudState>, AppError>
{
    let Some(text) = client_files::read_text(&account.join(app_id).join("remotecache.vdf"))? else
    {
        return Ok(None);
    };
    let cache = key_values::read_text(&text)?;
    let mut cloud = CloudState::default();
    for (_, file) in cache.table(app_id).into_iter().flat_map(Table::tables)
    {
        cloud.files = cloud.files.saturating_add(1);
        cloud.bytes = cloud.bytes.saturating_add(file.number("size").unwrap_or_default());
        cloud.newest_unix = cloud.newest_unix.max(moment(file, "time"));
    }
    return Ok(Some(cloud));
}

/// The screenshots the account took in the app, the oldest first.
pub(crate) fn read_screenshots(account: &Path, app_id: &str) -> Result<Vec<Screenshot>, AppError>
{
    let folder = account.join("760");
    let Some(text) = client_files::read_text(&folder.join("screenshots.vdf"))? else
    {
        return Ok(Vec::new());
    };
    let list = key_values::read_text(&text)?;
    let of_app = list.at(&["screenshots", app_id]);
    let mut screenshots: Vec<Screenshot> = of_app
        .into_iter()
        .flat_map(Table::tables)
        .filter_map(|(_, taken)| {
            return Some(Screenshot {
                file: file_in(&folder, taken.text("filename")?)?,
                thumbnail: taken.text("thumbnail").and_then(|name| return file_in(&folder, name)),
                taken_unix: moment(taken, "creation"),
                width: taken.number("width"),
                height: taken.number("height"),
                caption: taken.text("caption").map(str::to_string),
            });
        })
        .collect();
    screenshots.sort_by_key(|screenshot| return screenshot.taken_unix);
    return Ok(screenshots);
}

/// A file that the list names below `remote`; a name that leads elsewhere is none.
fn file_in(folder: &Path, name: &str) -> Option<PathBuf>
{
    let is_inside = Path::new(name).components().all(|part| return matches!(part, std::path::Component::Normal(_)));
    return is_inside.then(|| return folder.join("remote").join(name));
}
