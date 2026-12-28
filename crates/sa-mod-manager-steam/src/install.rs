//! `appmanifest_<app>.acf`: what is installed of a game, and where.

use sa_mod_manager_foundation::app_error::AppError;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use crate::client_files;
use crate::key_values::{self, Table};

/// Bits of `StateFlags`.
const UPDATE_REQUIRED: u64 = 2;
const FULLY_INSTALLED: u64 = 4;

/// One game as Steam installed it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Install
{
    pub name: Option<String>,
    pub library: PathBuf,
    pub folder: PathBuf,
    pub build_id: Option<u64>,
    /// Everything of it is there.
    pub is_complete: bool,
    /// Steam wants to put another build in.
    pub is_update_waiting: bool,
    pub size_bytes: Option<u64>,
    pub updated_unix: Option<u64>,
    pub last_played_unix: Option<u64>,
    pub language: Option<String>,
    /// The beta branch it follows, when it is not the public one.
    pub branch: Option<String>,
    /// When Steam updates it: `always`, `when it is started` or `first of all`.
    pub updates: Option<&'static str>,
    pub depots: Vec<Depot>,
    pub workshop_items: usize,
}

/// One part of the installed files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Depot
{
    pub id: String,
    /// Which state of the part it is.
    pub manifest: Option<String>,
    pub size_bytes: Option<u64>,
    /// The extra content it belongs to.
    pub dlc: Option<String>,
}

/// The game in the first of the libraries that has it.
pub(crate) fn read_install(app_id: &str, libraries: &[PathBuf]) -> Result<Option<Install>, AppError>
{
    for library in libraries
    {
        let steamapps = library.join("steamapps");
        let Some(text) = client_files::read_text(&steamapps.join(format!("appmanifest_{app_id}.acf")))? else
        {
            continue;
        };
        let file = key_values::read_text(&text)?;
        let state = file.table("AppState").ok_or_else(|| return AppError::Usage("the manifest has no `AppState`".to_string()))?;
        return Ok(Some(install_of(state, app_id, library)));
    }
    return Ok(None);
}

fn install_of(state: &Table, app_id: &str, library: &Path) -> Install
{
    let steamapps = library.join("steamapps");
    let flags = state.number("StateFlags").unwrap_or_default();
    let build_id = state.number("buildid");
    let target = state.number("TargetBuildID").filter(|target| return *target != 0);
    let config = state.table("UserConfig").or_else(|| return state.table("MountedConfig"));
    let of_config = |key: &str| return config.and_then(|config| return config.text(key)).map(str::to_string);
    let depots = state.table("InstalledDepots").into_iter().flat_map(Table::tables).map(|(id, depot)| {
        return Depot {
            id: id.to_string(),
            manifest: depot.text("manifest").map(str::to_string),
            size_bytes: depot.number("size"),
            dlc: depot.text("dlcappid").map(str::to_string),
        };
    });
    return Install {
        name: state.text("name").map(str::to_string),
        library: library.to_path_buf(),
        folder: steamapps.join("common").join(state.text("installdir").unwrap_or_default()),
        build_id,
        is_complete: flags & FULLY_INSTALLED != 0,
        is_update_waiting: flags & UPDATE_REQUIRED != 0 || target.is_some_and(|target| return build_id != Some(target)),
        size_bytes: state.number("SizeOnDisk"),
        updated_unix: moment(state, "LastUpdated"),
        last_played_unix: moment(state, "LastPlayed"),
        language: of_config("language"),
        branch: of_config("BetaKey").filter(|branch| return branch != "public"),
        updates: state.number("AutoUpdateBehavior").and_then(when_it_updates),
        depots: depots.collect(),
        workshop_items: folders_in(&steamapps.join("workshop").join("content").join(app_id)),
    };
}

fn when_it_updates(behavior: u64) -> Option<&'static str>
{
    return match behavior
    {
        0 => Some("always"),
        1 => Some("when it is started"),
        2 => Some("first of all"),
        _ => None,
    };
}

/// A moment in seconds since the Unix epoch; Steam writes zero for never.
pub(crate) fn moment(table: &Table, key: &str) -> Option<u64>
{
    return table.number(key).filter(|unix| return *unix != 0);
}

fn folders_in(folder: &Path) -> usize
{
    return fs::read_dir(folder).map_or(0, |entries| return entries.flatten().filter(|entry| return entry.path().is_dir()).count());
}
