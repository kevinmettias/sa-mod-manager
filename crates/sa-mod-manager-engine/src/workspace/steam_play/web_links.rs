//! The pages about a game at Steam and at the sites that follow Steam. The
//! manager reads none of them: it opens one in the browser when a person asks.

use crate::prelude::{AppError, Serialize};
use std::process::Command;
use super::web_pages;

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

/// Open a page in the person's browser. Only a click or a command of theirs may
/// lead here.
pub fn open_in_browser(link: &SteamLink) -> Result<(), AppError>
{
    // The address comes from the list of pages and holds a number: nothing in
    // it means anything to the system that opens it.
    #[cfg(windows)]
    let started = Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", &link.url]).spawn();
    #[cfg(not(windows))]
    let started = Command::new("xdg-open").arg(&link.url).spawn();
    return started.map(drop).map_err(|error| return AppError::Tool(format!("the browser cannot be opened: {error}; the page is {}", link.url)));
}
