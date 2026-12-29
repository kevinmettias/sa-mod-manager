//! The pages about the game on the web. They open in the browser; the manager
//! reads none of them.

use eframe::egui;
use super::play_record::note;
use super::super::hint::{Explained, Hint};
use super::super::hints;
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
    titled_card(ui, Icon::Link, &hints::steam::ON_THE_WEB, |ui| {
        // Pages about achievements lead nowhere for a game that has none.
        let is_empty_page = |link: &&SteamLink| return super::has_no_awards(game) && (link.id.contains("achievements") || link.id.starts_with("steamhunters"));
        let links: Vec<&SteamLink> = game.links.iter().filter(|link| return !is_empty_page(link)).collect();
        for (site, links) in by_site(&links)
        {
            ui.label(theme::strong(ui, site, theme::BODY_SIZE)).explained(about_site(site));
            ui.horizontal_wrapped(|ui| {
                for link in links
                {
                    let hint = about_page(link.id).named(link.name).about(link.url.as_str());
                    if labeled_button(ui, Icon::Link, &short_name(link), Weight::Plain).explained(hint).clicked()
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
fn by_site<'l>(links: &[&'l SteamLink]) -> Vec<(&'static str, Vec<&'l SteamLink>)>
{
    let site_of = |link: &SteamLink| return SITES.into_iter().find(|site| return link.name.starts_with(site)).unwrap_or("Steam");
    return ["Steam"].into_iter().chain(SITES).map(|site| {
        return (site, links.iter().copied().filter(|link| return site_of(link) == site).collect::<Vec<_>>());
    }).filter(|(_, links)| return !links.is_empty()).collect();
}

fn about_site(site: &str) -> &'static Hint
{
    return match site
    {
        "SteamDB" => &hints::steam::SITE_STEAMDB,
        "Steam Hunters" => &hints::steam::SITE_STEAM_HUNTERS,
        _ => &hints::steam::SITE_STEAM,
    };
}

/// What a page is good for, by the name that the command line has for it.
fn about_page(id: &str) -> &'static Hint
{
    return match id
    {
        "store" => &hints::steam::WEB_STORE,
        "community" => &hints::steam::WEB_COMMUNITY,
        "guides" => &hints::steam::WEB_GUIDES,
        "news" => &hints::steam::WEB_NEWS,
        "achievements" => &hints::steam::WEB_ALL_PLAYERS,
        "my-achievements" => &hints::steam::WEB_YOUR_AWARDS,
        "my-screenshots" => &hints::steam::WEB_YOUR_SCREENSHOTS,
        "steamdb" => &hints::steam::WEB_DB,
        "steamdb-charts" => &hints::steam::WEB_DB_PLAYERS,
        "steamdb-patches" => &hints::steam::WEB_DB_PATCHES,
        "steamdb-achievements" => &hints::steam::WEB_DB_AWARDS,
        "steamdb-depots" => &hints::steam::WEB_DB_DEPOTS,
        "steamdb-dlc" => &hints::steam::WEB_DB_EXTRAS,
        "steamdb-history" => &hints::steam::WEB_DB_HISTORY,
        "steamhunters" => &hints::steam::WEB_HUNTERS_AWARDS,
        "steamhunters-app" => &hints::steam::WEB_HUNTERS,
        _ => &hints::steam::PAGE_ON_THE_WEB,
    };
}

/// Its name without the site, which stands over it: `Players` for `SteamDB: players`.
fn short_name(link: &SteamLink) -> String
{
    let page = link.name.split_once(": ").map_or(link.name, |(_, page)| return page);
    let mut letters = page.chars();
    return letters.next().map(|first| return first.to_uppercase().chain(letters).collect()).unwrap_or_default();
}

fn news(ui: &mut egui::Ui, news: &[NewsItem])
{
    let official: Vec<&NewsItem> = news.iter().filter(|item| return item.official).take(NEWS_SHOWN).collect();
    if official.is_empty()
    {
        return;
    }
    ui.add_space(4.0);
    ui.label(theme::strong(ui, hints::steam::MAKER_NEWS.name, theme::BODY_SIZE)).explained(&hints::steam::MAKER_NEWS);
    for item in official
    {
        let about = hints::steam::NEWS_ITEM.named(item.title.as_str()).about(item.text.as_str());
        let title = egui::RichText::new(item.title.as_str()).color(theme::ink(ui, colors(ui).accent));
        let response = ui.add(egui::Label::new(title).wrap().sense(egui::Sense::click()));
        if response.on_hover_cursor(egui::CursorIcon::PointingHand).explained(about.clone()).clicked()
        {
            ui.ctx().open_url(egui::OpenUrl::new_tab(&item.address));
        }
        note(ui, &day_of(item.unix)).explained(about);
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::steam_play::web_pages;

    #[test]
    fn every_page_is_explained_by_the_hint_with_its_name()
    {
        for page in web_pages()
        {
            assert_eq!(about_page(page.id).name, page.name, "{}", page.id);
        }
    }

    #[test]
    fn the_pages_stand_under_their_site()
    {
        let link = |id: &'static str, name: &'static str| return SteamLink { id, name, url: format!("https://example.org/{id}"), is_personal: false };
        let links = [link("a", "Steam store"), link("b", "SteamDB: players"), link("c", "Steam Hunters"), link("d", "SteamDB")];
        let links: Vec<&SteamLink> = links.iter().collect();
        let told: Vec<(&str, Vec<String>)> = by_site(&links).into_iter().map(|(site, links)| return (site, links.into_iter().map(short_name).collect())).collect();
        let names = |names: &[&str]| return names.iter().map(|name| return (*name).to_string()).collect::<Vec<_>>();
        assert_eq!(told, [("Steam", names(&["Steam store"])), ("SteamDB", names(&["Players", "SteamDB"])), ("Steam Hunters", names(&["Steam Hunters"]))]);
    }
}
