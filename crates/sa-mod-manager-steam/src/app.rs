//! All that Steam keeps on this computer about one game, in one place.

#[cfg(test)]
mod tests;

use sa_mod_manager_foundation::app_error::AppError;
use serde::Serialize;
use std::path::{Path, PathBuf};
use crate::achievements::{self, Achievement, Stat};
use crate::catalog::{Catalog, CatalogEntry};
use crate::install::{self, Install};
use crate::library_cache;
use crate::licences;
use crate::pictures::{self, Picture};
use crate::played::{self, CloudState, Played, Screenshot};

/// Where Steam's files are.
pub struct SteamPlaces<'a>
{
    /// The folder of the client.
    pub client: &'a Path,
    /// The account's folder below `userdata`, by its name.
    pub account: Option<&'a str>,
    /// The folders that games are installed in.
    pub libraries: &'a [PathBuf],
}

/// One game as Steam knows it on this computer.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SteamApp
{
    pub app_id: String,
    pub name: Option<String>,
    pub install: Option<Install>,
    pub played: Option<Played>,
    pub achievements: Vec<Achievement>,
    pub stats: Vec<Stat>,
    pub dlc: Vec<Dlc>,
    /// Nothing for a game without Steam Cloud.
    pub cloud: Option<CloudState>,
    pub screenshots: Vec<Screenshot>,
    pub pictures: Vec<Picture>,
    pub catalog: Option<CatalogEntry>,
    /// What could not be told, and why.
    pub gaps: Vec<Gap>,
}

/// Extra content of a game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Dlc
{
    pub app_id: String,
    pub name: Option<String>,
    pub installed: bool,
    /// Whether a package on this computer has it; nothing when that is not known.
    pub owned: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Gap
{
    pub about: &'static str,
    pub reason: String,
}

impl SteamApp
{
    /// How many of the achievements are unlocked.
    pub fn unlocked(&self) -> usize
    {
        return self.achievements.iter().filter(|achievement| return achievement.unlocked).count();
    }

    /// Whether Steam has a newer public build than the one that is installed.
    pub fn is_outdated(&self) -> bool
    {
        let Some(install) = &self.install else
        {
            return false;
        };
        let newest = self.catalog.as_ref().and_then(|catalog| return catalog.public_build_id);
        let is_behind = install.branch.is_none() && install.build_id.zip(newest).is_some_and(|(own, newest)| return own < newest);
        return install.is_update_waiting || is_behind;
    }

    fn gap(&mut self, about: &'static str, reason: impl Into<String>)
    {
        self.gaps.push(Gap { about, reason: reason.into() });
    }

    /// What was read, or a gap in its place.
    fn read<Part: Default>(&mut self, about: &'static str, part: Result<Part, AppError>) -> Part
    {
        return part.unwrap_or_else(|error| {
            self.gap(about, error.to_string());
            return Part::default();
        });
    }
}

/// Read everything about one app. What cannot be read is a gap, never a failure.
pub fn read_app(app_id: &str, places: &SteamPlaces<'_>) -> SteamApp
{
    let mut app = SteamApp { app_id: app_id.to_string(), ..SteamApp::default() };
    app.install = app.read("install", install::read_install(app_id, places.libraries));
    if app.install.is_none() && !app.gaps.iter().any(|gap| return gap.about == "install")
    {
        app.gap("install", "Steam has not installed it on this computer");
    }
    read_catalog(&mut app, places.client);
    read_standing(&mut app, places);
    let account = places.account.map(|account| return places.client.join("userdata").join(account));
    match &account
    {
        Some(account) => read_account(&mut app, account),
        None => app.gap("account", "no account has used Steam on this computer"),
    }
    app.pictures = pictures::read_pictures(places.client, app_id);
    app.name = app.install.as_ref().and_then(|install| return install.name.clone())
        .or_else(|| return app.catalog.as_ref().and_then(|catalog| return catalog.name.clone()))
        .or_else(|| return app.name.take());
    return app;
}

fn read_catalog(app: &mut SteamApp, client: &Path)
{
    let opened = Catalog::open(client).map(Some);
    let catalog = app.read("catalog", opened);
    if let Some(catalog) = &catalog
    {
        let entry = catalog.entry(&app.app_id);
        let is_read = entry.is_ok();
        app.catalog = app.read("catalog", entry);
        if is_read && app.catalog.is_none()
        {
            app.gap("catalog", "Steam's list of apps on this computer does not have it");
        }
    }
    let installed: Vec<String> = app.install.iter().flat_map(|install| return &install.depots).filter_map(|depot| return depot.dlc.clone()).collect();
    let mut listed = app.catalog.as_ref().map(|catalog| return catalog.dlc.clone()).unwrap_or_default();
    listed.extend(installed.iter().filter(|dlc| return !listed.contains(dlc)).cloned().collect::<Vec<_>>());
    if listed.is_empty()
    {
        return;
    }
    let owned = app.read("owned dlc", licences::read_licensed_apps(client).map(Some));
    app.dlc = listed
        .into_iter()
        .map(|dlc| {
            let entry = catalog.as_ref().and_then(|catalog| return catalog.entry(&dlc).ok().flatten());
            return Dlc {
                name: entry.and_then(|entry| return entry.name),
                installed: installed.contains(&dlc),
                owned: owned.as_ref().map(|owned| return owned.contains(&dlc)),
                app_id: dlc,
            };
        })
        .collect();
}

fn read_standing(app: &mut SteamApp, places: &SteamPlaces<'_>)
{
    let standing = achievements::read_standing(places.client, &app.app_id, places.account);
    let is_read = standing.is_ok();
    let Some(standing) = app.read("achievements", standing) else
    {
        if is_read
        {
            app.gap("achievements", "the game has none, or Steam has not fetched their list; it does when the game starts");
        }
        return;
    };
    if !standing.has_record && !standing.achievements.is_empty()
    {
        app.gap("achievements", "Steam keeps no record of this account's on this computer, so all of them read as locked");
    }
    app.name = standing.game;
    app.achievements = standing.achievements;
    app.stats = standing.stats;
}

fn read_account(app: &mut SteamApp, account: &Path)
{
    let of_app = played::read_account_app(account, &app.app_id);
    let is_read = of_app.is_ok();
    let of_app = app.read("play time", of_app);
    if is_read && of_app.is_none()
    {
        app.gap("play time", "the account has never started it on this computer");
    }
    app.cloud = app.read("cloud", played::read_cloud(account, &app.app_id));
    let quota = app.catalog.as_ref().and_then(|catalog| return catalog.cloud_quota_bytes);
    if let Some(cloud) = &mut app.cloud
    {
        cloud.quota_bytes = quota;
        cloud.last_sync = of_app.as_ref().and_then(|of_app| return of_app.last_sync.clone());
    }
    app.played = of_app.map(|of_app| return of_app.played);
    app.screenshots = app.read("screenshots", played::read_screenshots(account, &app.app_id));
    if app.achievements.is_empty()
    {
        return;
    }
    let mut percents = app.read("global percentages", library_cache::read_global_percents(account, &app.app_id));
    for achievement in &mut app.achievements
    {
        achievement.global_percent = percents.remove(&achievement.id);
    }
}
