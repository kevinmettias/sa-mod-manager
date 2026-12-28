//! The pages about the game on the web. They open in the browser; the manager
//! reads none of them.

use eframe::egui;
use super::play_record::note;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::day_of;
use super::super::page_parts::titled_card;
use crate::theme::{self, colors};
use crate::workspace::steam_play::{NewsItem, SteamGame, SteamLink};

/// The sites, by how the names of their pages begin.
const SITES: [&str; 2] = ["SteamDB", "Steam Hunters"];

const NEWS_SHOWN: usize = 4;

pub(super) fn web_card(ui: &mut egui::Ui, game: &SteamGame)
{
    titled_card(ui, Icon::Link, "On the web", |ui| {
        for (site, links) in by_site(&game.links)
        {
            ui.label(theme::strong(ui, site, theme::BODY_SIZE));
            ui.horizontal_wrapped(|ui| {
                for link in links
                {
                    let mut hint = link.url.clone();
                    if link.is_personal
                    {
                        hint.push_str("\nShows your own page when you are signed in at Steam in the browser");
                    }
                    if labeled_button(ui, Icon::Link, short_name(link), Weight::Plain).on_hover_text(hint).clicked()
                    {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(&link.url));
                    }
                }
            });
        }
        if let Some(online) = &game.online
        {
            news(ui, &online.news);
        }
    });
}

/// The pages of each site together, Steam's own first.
fn by_site(links: &[SteamLink]) -> Vec<(&'static str, Vec<&SteamLink>)>
{
    let site_of = |link: &SteamLink| return SITES.into_iter().find(|site| return link.name.starts_with(site)).unwrap_or("Steam");
    return ["Steam"].into_iter().chain(SITES).map(|site| {
        return (site, links.iter().filter(|link| return site_of(link) == site).collect::<Vec<_>>());
    }).filter(|(_, links)| return !links.is_empty()).collect();
}

/// Its name without the site, which stands over it: `Players` for `SteamDB: players`.
fn short_name(link: &SteamLink) -> &str
{
    return link.name.split_once(": ").map_or(link.name, |(_, page)| return page);
}

fn news(ui: &mut egui::Ui, news: &[NewsItem])
{
    let official: Vec<&NewsItem> = news.iter().filter(|item| return item.official).take(NEWS_SHOWN).collect();
    if official.is_empty()
    {
        return;
    }
    ui.add_space(4.0);
    ui.label(theme::strong(ui, "News from its maker", theme::BODY_SIZE));
    for item in official
    {
        let title = egui::RichText::new(item.title.as_str()).color(theme::ink(ui, colors(ui).accent));
        let response = ui.add(egui::Label::new(title).wrap().sense(egui::Sense::click()));
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(&item.text).clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&item.address));
        }
        note(ui, &day_of(item.unix));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn the_pages_stand_under_their_site()
    {
        let link = |id: &'static str, name: &'static str| return SteamLink { id, name, url: format!("https://example.org/{id}"), is_personal: false };
        let links = [link("a", "Steam store"), link("b", "SteamDB: players"), link("c", "Steam Hunters"), link("d", "SteamDB")];
        let told: Vec<(&str, Vec<&str>)> = by_site(&links).into_iter().map(|(site, links)| return (site, links.into_iter().map(short_name).collect())).collect();
        assert_eq!(told, [("Steam", vec!["Steam store"]), ("SteamDB", vec!["players", "SteamDB"]), ("Steam Hunters", vec!["Steam Hunters"])]);
    }
}
