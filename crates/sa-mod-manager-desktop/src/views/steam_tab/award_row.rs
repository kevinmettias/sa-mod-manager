//! One achievement: its picture, what it asks for, how far the open save is
//! with it, and when it was unlocked or how many players have it.

use eframe::egui::{self, Align, Color32, CornerRadius, Layout, Rect, Sense, Vec2, pos2, vec2};
use super::award_list::Award;
use super::super::compact_text::as_sentence;
use super::super::hint::{Explained, Said};
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::{lasting, when};
use super::super::page_parts::thousands;
use super::super::progress_marks::progress_bar;
use crate::capabilities::progress::{AchievementStanding, LeftForAchievement};
use crate::theme::{self, colors};
use crate::workspace::steam_play::SteamHistory;

const PICTURE_SIDE: f32 = 46.0;

/// The column with the date or the share of the players.
const SIDE_WIDTH: f32 = 216.0;
const PICTURE_GROUND: Color32 = Color32::from_rgb(28, 34, 43);
const LEAST_WORDS: f32 = 160.0;

/// How long the bar is at the most, and its part of the line: the words behind it say more.
const LONGEST_BAR: f32 = 190.0;
const BAR_SHARE: f32 = 0.4;

/// How many of the things that are left are named.
const NAMED_LEFT: usize = 4;

/// More categories than this at once are no list of what is left any more.
const MOST_LISTS: usize = 4;

/// Fewer players than this many in a hundred have a rare one.
const RARE: f64 = 5.0;

/// What a click on a row asks for.
pub(super) enum Asked
{
    /// Read this hidden one after all.
    Reveal(String),
    /// The checklist, with what is left of these categories.
    List(Vec<String>),
    /// The map, with what is left of this category and nothing else.
    OnMap(String),
}

pub(super) fn award_row(
    ui: &mut egui::Ui,
    award: &Award<'_>,
    picture: Option<&egui::TextureHandle>,
    is_revealed: bool,
    history: &SteamHistory,
) -> Option<Asked>
{
    let mut asked = None;
    let is_told = !award.is_secret() || is_revealed;
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let state = if award.achievement.unlocked { "You have it" } else { "You do not have it yet" };
        let about = if is_told { hints::steam::AWARD.named(award.achievement.name.as_str()).now(state) } else { Said::from(&hints::steam::AWARD_HIDDEN) };
        paint_picture(ui, picture, award.achievement.unlocked).explained(about.clone());
        let words = (ui.available_width() - SIDE_WIDTH - 12.0).max(LEAST_WORDS);
        ui.allocate_ui_with_layout(vec2(words, 0.0), Layout::top_down(Align::Min), |ui| {
            ui.set_width(words);
            ui.spacing_mut().item_spacing.y = 3.0;
            if !is_told
            {
                ui.label(theme::strong(ui, hints::steam::AWARD_HIDDEN.name, theme::BODY_SIZE)).explained(about);
                if labeled_button(ui, Icon::Eye, "Show it", Weight::Plain).explained(&hints::steam::AWARD_SHOW).clicked()
                {
                    asked = Some(Asked::Reveal(award.achievement.id.clone()));
                }
                return;
            }
            ui.label(theme::strong(ui, award.achievement.name.as_str(), theme::BODY_SIZE)).explained(about.clone());
            if !award.achievement.description.is_empty()
            {
                ui.add(egui::Label::new(theme::muted(ui, award.achievement.description.as_str())).wrap()).explained(about);
            }
            if !award.achievement.unlocked
            {
                standing_lines(ui, award);
            }
        });
        ui.allocate_ui_with_layout(vec2(SIDE_WIDTH, 0.0), Layout::top_down(Align::Max), |ui| {
            ui.set_width(SIDE_WIDTH);
            ui.spacing_mut().item_spacing.y = 3.0;
            side_words(ui, award, history);
            if is_told
            {
                let line = vec2(SIDE_WIDTH, ui.spacing().interact_size.y);
                ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    asked = ways_to_the_rest(ui, award).or(asked.take());
                });
            }
        });
    });
    ui.add_space(4.0);
    return asked;
}

fn paint_picture(ui: &mut egui::Ui, picture: Option<&egui::TextureHandle>, is_unlocked: bool) -> egui::Response
{
    let (area, response) = ui.allocate_exact_size(Vec2::splat(PICTURE_SIDE), Sense::hover());
    let colors = colors(ui);
    let corner = CornerRadius::same(theme::CONTROL_CORNER);
    match picture
    {
        Some(picture) =>
        {
            // One that is still to get is dim, as in Steam itself. On a pale page it
            // would be gone, so the ground under it is dark there too.
            ui.painter().rect_filled(area, corner, PICTURE_GROUND);
            let tint = if is_unlocked { Color32::WHITE } else { Color32::from_white_alpha(85) };
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().add(egui::epaint::RectShape::filled(area, corner, tint).with_texture(picture.id(), whole));
        }
        None =>
        {
            ui.painter().rect_filled(area, corner, colors.hovered);
            let color = if is_unlocked { colors.done } else { colors.faint };
            Icon::Award.paint(ui.painter(), area.center(), PICTURE_SIDE * 0.55, color);
        }
    }
    return response;
}

/// How far the save is, and what is left.
fn standing_lines(ui: &mut egui::Ui, award: &Award<'_>)
{
    // What takes one thing is done or not; what that is stands below.
    let is_one_thing = award.standing.is_some_and(|standing| return standing.needed == 1 && !standing.is_met() && !standing.left.is_empty());
    if let Some(share) = award.share().filter(|_| return !is_one_thing)
    {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let words = award.standing.map_or_else(|| return reported_in_words(award), standing_in_words);
            let width = (ui.available_width() * BAR_SHARE).min(LONGEST_BAR);
            progress_bar(ui, width, share).explained(hints::steam::AWARD_PROGRESS.now(words.as_str()));
            ui.add(egui::Label::new(theme::muted(ui, words.as_str())).wrap()).explained(&hints::steam::AWARD_PROGRESS);
        });
    }
    let Some(standing) = award.standing else
    {
        if let Some(reason) = award.untold
        {
            ui.add(egui::Label::new(theme::muted(ui, as_sentence(reason))).wrap()).explained(&hints::steam::AWARD_UNTOLD);
        }
        return;
    };
    if !standing.left.is_empty() && !standing.is_met()
    {
        ui.add(egui::Label::new(theme::muted(ui, left_in_words(standing))).wrap()).explained(&hints::steam::AWARD_LEFT);
    }
    if let Some(also) = &standing.also
    {
        ui.add(egui::Label::new(theme::muted(ui, as_sentence(also))).wrap()).explained(&hints::steam::AWARD_ALSO);
    }
}

/// What leads to the things that are left, in the checklist and on the map.
fn ways_to_the_rest(ui: &mut egui::Ui, award: &Award<'_>) -> Option<Asked>
{
    let standing = award.standing.filter(|standing| return !award.achievement.unlocked && !standing.is_met())?;
    let categories = categories_of(standing)?;
    let mut asked = None;
    if labeled_button(ui, Icon::Completion, "Checklist", Weight::Plain).explained(&hints::steam::AWARD_CHECKLIST).clicked()
    {
        asked = Some(Asked::List(categories.iter().map(|category| return (*category).to_string()).collect()));
    }
    if let [only] = categories.as_slice()
        && award.mapped.is_some_and(|mapped| return mapped.contains(*only))
        && labeled_button(ui, Icon::Map, "Map", Weight::Plain).explained(&hints::steam::AWARD_MAP).clicked()
    {
        asked = Some(Asked::OnMap((*only).to_string()));
    }
    return asked;
}

/// `31 of 50 stunt jumps in this save`.
fn standing_in_words(standing: &AchievementStanding) -> String
{
    if standing.is_met()
    {
        return "This save has everything it asks for".to_string();
    }
    let unknown = if standing.unknown == 0 { String::new() } else { format!(", {} not known", standing.unknown) };
    let figure = |count: u64| return thousands(usize::try_from(count).unwrap_or(usize::MAX));
    return format!("{} of {} {} in this save{unknown}", figure(standing.done), figure(standing.needed), standing.what);
}

fn reported_in_words(award: &Award<'_>) -> String
{
    return award.achievement.reported.as_ref().map(|reported| {
        return format!("{:.0} of {:.0}, as the game told Steam", reported.reached, reported.needed);
    }).unwrap_or_default();
}

/// `Left: Stunt jump 3, Stunt jump 7 and 17 more`, or `Any 3 of: …` where not
/// all of them are asked for.
fn left_in_words(standing: &AchievementStanding) -> String
{
    let wanted = standing.needed.saturating_sub(standing.done);
    let is_a_choice = standing.unknown == 0 && u64::try_from(standing.left.len()).is_ok_and(|left| return left > wanted);
    let start = if is_a_choice { format!("Any {wanted} of") } else { "Left".to_string() };
    let named: Vec<String> = standing.left.iter().take(NAMED_LEFT).map(LeftForAchievement::in_words).collect();
    let more = standing.left.len().saturating_sub(NAMED_LEFT);
    let more = if more == 0 { String::new() } else { format!(" and {more} more") };
    return format!("{start}: {}{more}", named.join(", "));
}

/// The categories of the checklist that have all that is left. A value that is
/// on no list, or too many lists, lead nowhere.
fn categories_of(standing: &AchievementStanding) -> Option<Vec<&str>>
{
    let mut categories = Vec::new();
    for left in &standing.left
    {
        let (category, _) = left.key.split_once('/')?;
        if !categories.contains(&category)
        {
            categories.push(category);
        }
    }
    return (!categories.is_empty() && categories.len() <= MOST_LISTS).then_some(categories);
}

fn side_words(ui: &mut egui::Ui, award: &Award<'_>, history: &SteamHistory)
{
    if award.achievement.unlocked
    {
        let unlocked = award.achievement.unlocked_unix;
        let text = unlocked.map_or_else(|| return "Unlocked".to_string(), when);
        let response = ui.add(egui::Label::new(egui::RichText::new(text).size(theme::SMALL_SIZE).color(theme::ink(ui, colors(ui).done))).wrap());
        let session = unlocked.and_then(|unix| return history.session_at(unix).map(|session| return (unix, session))).map(|(unix, session)| {
            let into = lasting(unix.saturating_sub(session.started_unix));
            let with = session.profile.as_ref().map(|profile| return format!(", with the profile {profile}")).unwrap_or_default();
            return format!("{into} into that session{with}.");
        });
        let without_date = if unlocked.is_none() { "Steam does not say when it was." } else { "" };
        response.explained(hints::steam::AWARD_DATE.about(session.unwrap_or_else(|| return without_date.to_string())));
    }
    if let Some(percent) = award.had_by
    {
        let text = egui::RichText::new(format!("{} of all players", percent_in_words(percent))).size(theme::SMALL_SIZE);
        let is_rare = percent < RARE;
        let color = if is_rare { theme::ink(ui, colors(ui).accent) } else { colors(ui).muted };
        ui.label(text.color(color)).explained(hints::steam::AWARD_HAD_BY.about(if is_rare { "This is a rare one." } else { "" }));
    }
}

fn percent_in_words(percent: f64) -> String
{
    return if percent < 10.0 { format!("{percent:.1}%") } else { format!("{percent:.0}%") };
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::steam_play::Achievement;

    fn standing(left: &[&str]) -> AchievementStanding
    {
        let left = left.iter().map(|key| return LeftForAchievement { key: (*key).to_string(), name: key.to_uppercase(), steps: None });
        return AchievementStanding { id: "a".to_string(), done: 1, needed: 6, unknown: 0, what: "jumps".to_string(), left: left.collect(), also: None };
    }

    #[test]
    fn what_is_left_is_told_in_short_and_leads_to_the_category_it_is_all_in()
    {
        let one_kind = standing(&["jumps/1", "jumps/2", "jumps/3", "jumps/4", "jumps/5"]);
        assert_eq!(standing_in_words(&one_kind), "1 of 6 jumps in this save");
        assert_eq!(left_in_words(&one_kind), "Left: JUMPS/1, JUMPS/2, JUMPS/3, JUMPS/4 and 1 more");
        assert_eq!(categories_of(&one_kind), Some(vec!["jumps"]));
        assert_eq!(categories_of(&standing(&["jumps/1", "races/1", "jumps/2"])), Some(vec!["jumps", "races"]));
        assert_eq!(categories_of(&standing(&["jumps/1", "player.kills"])), None, "a value is on no list");
        let choice = AchievementStanding { done: 4, ..standing(&["jumps/1", "jumps/2", "jumps/3"]) };
        assert_eq!(left_in_words(&choice), "Any 2 of: JUMPS/1, JUMPS/2, JUMPS/3");
    }

    #[test]
    fn a_hidden_one_says_nothing_until_it_is_asked_for()
    {
        let achievement = Achievement { id: "end".to_string(), name: "The Butler".to_string(), hidden: true, ..Achievement::default() };
        let award = Award { achievement: &achievement, standing: None, untold: None, had_by: Some(2.345), mapped: None };
        let words = |is_revealed: bool| {
            let context = egui::Context::default();
            theme::install(&context);
            let drawn = context.run(egui::RawInput::default(), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    award_row(ui, &award, None, is_revealed, &SteamHistory::default());
                });
            });
            return format!("{:?}", drawn.shapes);
        };
        assert!(!words(false).contains("The Butler") && words(false).contains("A hidden achievement"));
        assert!(words(true).contains("The Butler") && words(true).contains("2.3% of all players"));
    }
}
