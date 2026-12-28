//! The pages about a game at Steam and at the sites that follow Steam. The
//! manager reads none of them: it opens one in the browser when a person asks.

use crate::prelude::{AppError, Path, Serialize};
use std::process::Command;
use super::{app_of_folder, web_pages};

/// A page that the browser can open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SteamLink
{
    /// What the command line calls it.
    pub id: &'static str,
    pub name: &'static str,
    pub url: String,
    /// It shows the page of whoever is signed in to the browser. The address
    /// itself names nobody.
    pub is_personal: bool,
}

impl SteamLink
{
    pub fn all_of(app_id: &str) -> Vec<Self>
    {
        return web_pages()
            .iter()
            .filter_map(|page| {
                let url = page.address_of(app_id)?;
                return Some(Self { id: page.id, name: page.name, url, is_personal: page.id.starts_with("my-") });
            })
            .collect();
    }
}

/// Have Steam start the game that is installed in this folder, as its own Play
/// button does. Only a click of the person may lead here.
pub fn play_through_steam(game_root: &Path) -> Result<(), AppError>
{
    let Some((app_id, _)) = app_of_folder(game_root) else
    {
        return Err(AppError::Usage("Steam does not know the game in this folder; start it in Steam".to_string()));
    };
    return open_address(&format!("steam://rungameid/{app_id}"))
        .map_err(|error| return AppError::Tool(format!("Steam cannot be asked to start the game: {error}")));
}

/// Open a page in the person's browser. Only a click or a command of theirs may
/// lead here.
pub fn open_in_browser(link: &SteamLink) -> Result<(), AppError>
{
    return open_address(&link.url)
        .map_err(|error| return AppError::Tool(format!("the browser cannot be opened: {error}; the page is {}", link.url)));
}

/// Hand an address to the program that the system has for it.
fn open_address(address: &str) -> std::io::Result<()>
{
    // The address comes from the list of pages and holds a number: nothing in
    // it means anything to the system that opens it.
    #[cfg(windows)]
    let started = Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", address]).spawn();
    #[cfg(not(windows))]
    let started = Command::new("xdg-open").arg(address).spawn();
    return started.map(drop);
}
