//! What Steam's servers tell everybody about a game: which addresses to ask and
//! how to read the answers. Asking is not done here. No address takes a key, an
//! account or anything else about the person: only the number of the app goes out.

#[cfg(test)]
mod tests;

use sa_mod_manager_foundation::app_error::AppError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// The questions that are asked about an app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question
{
    GlobalPercents,
    PlayersNow,
    News,
    Store,
}

pub const QUESTIONS: [Question; 4] = [Question::GlobalPercents, Question::PlayersNow, Question::News, Question::Store];

/// Steam mixes the press of every language into the news of a game and does not
/// say which is which, so more is asked for than is kept.
const NEWS_ASKED: usize = 30;
const NEWS_COUNT: usize = 5;
const NEWS_LENGTH: usize = 300;

/// The answers, with the time of each.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OnlineFacts
{
    pub app_id: String,
    pub asked_unix: u64,
    /// How much of all players have each achievement.
    pub global_percents: BTreeMap<String, f64>,
    pub global_percents_unix: Option<u64>,
    pub players_now: Option<u64>,
    pub players_now_unix: Option<u64>,
    /// How many played at each time it was asked, the oldest first.
    pub players: Vec<PlayersThen>,
    /// The newest first.
    pub news: Vec<NewsItem>,
    pub news_unix: Option<u64>,
    pub store: Option<StoreFacts>,
    pub store_unix: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayersThen
{
    pub unix: u64,
    pub players: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NewsItem
{
    pub unix: u64,
    pub title: String,
    /// Who wrote it: Steam's name for the feed.
    pub source: String,
    pub address: String,
    /// The maker of the game wrote it, and no magazine.
    pub official: bool,
    pub text: String,
}

/// The page of the store in short.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct StoreFacts
{
    /// With its currency, as the store writes it; nothing when it is not for sale.
    pub price: Option<String>,
    pub discount_percent: u64,
    pub recommendations: Option<u64>,
    pub release_date: Option<String>,
    pub achievements: Option<u64>,
}

impl Question
{
    /// What it is about, in words.
    pub fn about(self) -> &'static str
    {
        return match self
        {
            Self::GlobalPercents => "global percentages",
            Self::PlayersNow => "players now",
            Self::News => "news",
            Self::Store => "store",
        };
    }

    /// The address to ask; nothing for what is no number of an app.
    pub fn address(self, app_id: &str) -> Option<String>
    {
        if app_id.is_empty() || !app_id.chars().all(|digit| return digit.is_ascii_digit())
        {
            return None;
        }
        const API: &str = "https://api.steampowered.com";
        return Some(match self
        {
            Self::GlobalPercents =>
            {
                format!("{API}/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={app_id}&format=json")
            }
            Self::PlayersNow => format!("{API}/ISteamUserStats/GetNumberOfCurrentPlayers/v1/?appid={app_id}"),
            Self::News => format!("{API}/ISteamNews/GetNewsForApp/v2/?appid={app_id}&count={NEWS_ASKED}&maxlength={NEWS_LENGTH}&format=json"),
            Self::Store => format!("https://store.steampowered.com/api/appdetails?appids={app_id}&l=english"),
        });
    }

    /// Put the answer into `facts`. An answer without what was asked for is an
    /// error, and what was known before stays.
    pub fn take_answer(self, answer: &str, facts: &mut OnlineFacts, now_unix: u64) -> Result<(), AppError>
    {
        let answer: Value = serde_json::from_str(answer).map_err(|_| return self.unread())?;
        match self
        {
            Self::GlobalPercents =>
            {
                let list = answer.pointer("/achievementpercentages/achievements").and_then(Value::as_array).ok_or_else(|| return self.unread())?;
                facts.global_percents = list.iter().filter_map(percent_of).collect();
                facts.global_percents_unix = Some(now_unix);
            }
            Self::PlayersNow =>
            {
                let players = answer.pointer("/response/player_count").and_then(Value::as_u64).ok_or_else(|| return self.unread())?;
                facts.players_now = Some(players);
                facts.players_now_unix = Some(now_unix);
                facts.players.push(PlayersThen { unix: now_unix, players });
            }
            Self::News =>
            {
                let items = answer.pointer("/appnews/newsitems").and_then(Value::as_array).ok_or_else(|| return self.unread())?;
                facts.news = items.iter().filter_map(news_of).filter(|item| return is_in_latin_letters(&item.title)).take(NEWS_COUNT).collect();
                facts.news_unix = Some(now_unix);
            }
            Self::Store =>
            {
                let page = answer.get(&facts.app_id).filter(|page| return page.get("success") == Some(&Value::Bool(true)));
                let data = page.and_then(|page| return page.get("data")).ok_or_else(|| return self.unread())?;
                facts.store = Some(store_of(data));
                facts.store_unix = Some(now_unix);
            }
        }
        return Ok(());
    }

    fn unread(self) -> AppError
    {
        return AppError::Usage(format!("{}: Steam's answer does not have them", self.about()));
    }
}

fn percent_of(entry: &Value) -> Option<(String, f64)>
{
    let name = entry.get("name")?.as_str()?.to_string();
    let percent = entry.get("percent")?;
    // A number in older answers, a text in newer ones.
    let percent = percent.as_f64().or_else(|| return percent.as_str()?.trim().parse().ok())?;
    return percent.is_finite().then_some((name, percent));
}

/// Whether at least half of the letters are those of English.
fn is_in_latin_letters(title: &str) -> bool
{
    let letters = title.chars().filter(|letter| return letter.is_alphabetic()).count();
    let latin = title.chars().filter(char::is_ascii_alphabetic).count();
    return latin.saturating_mul(2) >= letters;
}

fn news_of(item: &Value) -> Option<NewsItem>
{
    let text = |key: &str| return item.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
    let address = text("url");
    return Some(NewsItem {
        unix: item.get("date")?.as_u64()?,
        title: text("title"),
        source: text("feedlabel"),
        // It is shown as something to click on.
        address: if address.starts_with("https://") { address } else { String::new() },
        official: item.get("feedname").and_then(Value::as_str) == Some("steam_community_announcements"),
        text: text("contents"),
    });
}

fn store_of(data: &Value) -> StoreFacts
{
    let price = |key: &str| return data.pointer(&format!("/price_overview/{key}"));
    return StoreFacts {
        price: price("final_formatted").and_then(Value::as_str).map(str::to_string),
        discount_percent: price("discount_percent").and_then(Value::as_u64).unwrap_or_default(),
        recommendations: data.pointer("/recommendations/total").and_then(Value::as_u64),
        release_date: data.pointer("/release_date/date").and_then(Value::as_str).map(str::to_string),
        achievements: data.pointer("/achievements/total").and_then(Value::as_u64),
    };
}
