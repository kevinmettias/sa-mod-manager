//! The pages about a game that a browser can open. The manager reads none of
//! them: SteamDB forbids programs to, and Steam Hunters says nothing of a way for
//! them. A link names an app and never an account.

/// One site that has pages about games.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WebPage
{
    /// What the command line calls it.
    pub id: &'static str,
    pub name: &'static str,
    /// Where it is; `{app}` stands for the number of the app.
    address: &'static str,
}

/// In the order they are offered.
const PAGES: [WebPage; 16] = [
    WebPage { id: "store", name: "Steam store", address: "https://store.steampowered.com/app/{app}/" },
    WebPage { id: "community", name: "Steam community", address: "https://steamcommunity.com/app/{app}" },
    WebPage { id: "guides", name: "Steam guides", address: "https://steamcommunity.com/app/{app}/guides/" },
    WebPage { id: "news", name: "Steam news", address: "https://store.steampowered.com/news/app/{app}" },
    WebPage { id: "achievements", name: "Achievements of all players", address: "https://steamcommunity.com/stats/{app}/achievements/" },
    // `my` is whoever is signed in to the browser, so no account is named.
    WebPage { id: "my-achievements", name: "Your achievements", address: "https://steamcommunity.com/my/stats/{app}/achievements/" },
    WebPage { id: "my-screenshots", name: "Your screenshots", address: "https://steamcommunity.com/my/screenshots/?appid={app}" },
    WebPage { id: "steamdb", name: "SteamDB", address: "https://steamdb.info/app/{app}/" },
    WebPage { id: "steamdb-charts", name: "SteamDB: players", address: "https://steamdb.info/app/{app}/charts/" },
    WebPage { id: "steamdb-patches", name: "SteamDB: patches", address: "https://steamdb.info/app/{app}/patchnotes/" },
    WebPage { id: "steamdb-achievements", name: "SteamDB: achievements", address: "https://steamdb.info/app/{app}/stats/" },
    WebPage { id: "steamdb-depots", name: "SteamDB: depots", address: "https://steamdb.info/app/{app}/depots/" },
    WebPage { id: "steamdb-dlc", name: "SteamDB: extra content", address: "https://steamdb.info/app/{app}/dlc/" },
    WebPage { id: "steamdb-history", name: "SteamDB: changes", address: "https://steamdb.info/app/{app}/history/" },
    WebPage { id: "steamhunters", name: "Steam Hunters: achievements", address: "https://steamhunters.com/apps/{app}/achievements" },
    WebPage { id: "steamhunters-app", name: "Steam Hunters", address: "https://steamhunters.com/apps/{app}" },
];

/// The page of one build, which SteamDB has by its number.
const BUILD_PAGE: &str = "https://steamdb.info/patchnotes/{build}/";

pub fn web_pages() -> &'static [WebPage]
{
    return &PAGES;
}

pub fn web_page(id: &str) -> Option<&'static WebPage>
{
    return PAGES.iter().find(|page| return page.id.eq_ignore_ascii_case(id));
}

impl WebPage
{
    /// The address for one app; nothing for what is no number of an app.
    pub fn address_of(&self, app_id: &str) -> Option<String>
    {
        let is_number = !app_id.is_empty() && app_id.chars().all(|digit| return digit.is_ascii_digit());
        return is_number.then(|| return self.address.replace("{app}", app_id));
    }
}

/// What SteamDB says of one build of a game.
pub fn build_page(build_id: u64) -> String
{
    return BUILD_PAGE.replace("{build}", &build_id.to_string());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn every_link_is_secure_and_names_the_app_alone()
    {
        for page in web_pages()
        {
            let address = page.address_of("4711").expect("a number of an app");
            assert!(address.starts_with("https://") && address.contains("4711") && !address.contains('{'), "{address}");
            assert!(!address.contains("/profiles/") && !address.contains("/id/"), "{address}");
            assert_eq!(web_page(page.id), Some(page));
        }
        assert_eq!(build_page(99), "https://steamdb.info/patchnotes/99/");
    }

    #[test]
    fn what_is_no_number_gives_no_link()
    {
        let store = web_page("STORE").expect("the store");
        for wrong in ["", "12/../../x", "12 34", "-1"]
        {
            assert_eq!(store.address_of(wrong), None, "{wrong}");
        }
    }
}
