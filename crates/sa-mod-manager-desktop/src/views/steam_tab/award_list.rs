//! The achievements of the game: which are listed and in which order, each with
//! how far the open save is with it.

use eframe::egui;
use super::award_row::{Asked, award_row};
use super::super::chips::choice;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::Icon;
use super::super::page_parts::{picker, titled_card};
use super::super::progress_marks::{progress_bar, share_of};
use super::super::search_field::search_field;
use super::super::super::state::UiTab;
use super::super::super::window::{AwardFilter, AwardOrder, ManagerWindow};
use crate::capabilities::progress::AchievementStanding;
use crate::theme;
use crate::workspace::steam_play::{Achievement, SteamGame};
use std::cmp::Ordering;
use std::collections::BTreeSet;

const SEARCH_WIDTH: f32 = 220.0;

/// One achievement, with what is known of how far the player is.
#[derive(Clone, Copy)]
pub(super) struct Award<'a>
{
    pub(super) achievement: &'a Achievement,
    /// What the open save says of it.
    pub(super) standing: Option<&'a AchievementStanding>,
    /// Why no save says anything of it.
    pub(super) untold: Option<&'a str>,
    /// How many of all players have it, in percent.
    pub(super) had_by: Option<f64>,
    /// The categories of the checklist that lie on the map.
    pub(super) mapped: Option<&'a BTreeSet<String>>,
}

impl Award<'_>
{
    /// How much of it is done, from 0 to 1; `None` when nothing tells.
    pub(super) fn share(&self) -> Option<f32>
    {
        if self.achievement.unlocked
        {
            return Some(1.0);
        }
        if let Some(standing) = self.standing
        {
            let count = |count: u64| return usize::try_from(count).unwrap_or(usize::MAX);
            return Some(share_of(count(standing.done), count(standing.needed)));
        }
        // cast: allow a share needs no more precision than f32
        return self.achievement.reported.as_ref().filter(|reported| return reported.needed > 0.0).map(|reported| {
            return (reported.reached / reported.needed).clamp(0.0, 1.0) as f32;
        });
    }

    /// It is not told before it is unlocked, unless the user asks.
    pub(super) fn is_secret(&self) -> bool
    {
        return self.achievement.hidden && !self.achievement.unlocked;
    }
}

/// Every achievement of the game in the order of the store.
fn awards<'a>(game: &'a SteamGame, standings: &'a [AchievementStanding], mapped: Option<&'a BTreeSet<String>>) -> Vec<Award<'a>>
{
    return game
        .app
        .achievements
        .iter()
        .map(|achievement| {
            let online = game.online.as_ref().and_then(|online| return online.global_percents.get(&achievement.id).copied());
            return Award {
                achievement,
                standing: standings.iter().find(|standing| return standing.id == achievement.id),
                untold: game.ties.as_ref().and_then(|ties| return ties.reason_untied(&achievement.id)),
                had_by: online.or(achievement.global_percent),
                mapped,
            };
        })
        .collect();
}

fn listed<'a>(mut awards: Vec<Award<'a>>, filter: AwardFilter, order: AwardOrder, search: &str) -> Vec<Award<'a>>
{
    let wanted = search.trim().to_lowercase();
    awards.retain(|award| {
        let is_in = match filter
        {
            AwardFilter::All => true,
            AwardFilter::ToGet => !award.achievement.unlocked,
            AwardFilter::Unlocked => award.achievement.unlocked,
        };
        // The words of a hidden one would give it away.
        let words = if award.is_secret() { String::new() } else { format!("{} {}", award.achievement.name, award.achievement.description).to_lowercase() };
        return is_in && (wanted.is_empty() || words.contains(&wanted));
    });
    awards.sort_by(|left, right| return compared(left, right, order));
    return awards;
}

fn compared(left: &Award<'_>, right: &Award<'_>, order: AwardOrder) -> Ordering
{
    let had = |award: &Award<'_>, unknown: f64| return award.had_by.unwrap_or(unknown);
    return match order
    {
        AwardOrder::Nearest => left
            .achievement
            .unlocked
            .cmp(&right.achievement.unlocked)
            .then_with(|| return right.achievement.unlocked_unix.cmp(&left.achievement.unlocked_unix))
            .then_with(|| return right.share().unwrap_or(-1.0).total_cmp(&left.share().unwrap_or(-1.0)))
            .then_with(|| return right.standing.is_some().cmp(&left.standing.is_some()))
            .then_with(|| return had(right, 0.0).total_cmp(&had(left, 0.0))),
        AwardOrder::Easiest => had(right, -1.0).total_cmp(&had(left, -1.0)),
        AwardOrder::Rarest => had(left, f64::MAX).total_cmp(&had(right, f64::MAX)),
        AwardOrder::Name => left.achievement.name.to_lowercase().cmp(&right.achievement.name.to_lowercase()),
    };
}

/// The hint of an order, which has the words of its entry.
fn order_hint(order: AwardOrder) -> &'static Hint
{
    return match order
    {
        AwardOrder::Nearest => &hints::steam::ORDER_NEAREST,
        AwardOrder::Easiest => &hints::steam::ORDER_EASIEST,
        AwardOrder::Rarest => &hints::steam::ORDER_RAREST,
        AwardOrder::Name => &hints::steam::ORDER_BY_NAME,
    };
}

impl ManagerWindow
{
    pub(super) fn award_card(&mut self, ui: &mut egui::Ui, game: &SteamGame, standings: &[AchievementStanding])
    {
        let mapped = self.completion.checklist.as_ref().map(|checklist| return &checklist.mapped);
        let all = awards(game, standings, mapped);
        let mut asked = None;
        titled_card(ui, Icon::Award, &hints::steam::AWARDS, |ui| {
            if all.is_empty()
            {
                let told = if super::has_no_awards(game) { "This game has none at Steam." } else { "Steam has not fetched them yet. It does when it starts the game for the first time." };
                ui.add(egui::Label::new(theme::muted(ui, told)).wrap()).explained(&hints::steam::NO_AWARDS);
                return;
            }
            let has = all.iter().filter(|award| return award.achievement.unlocked).count();
            progress_bar(ui, ui.available_width(), share_of(has, all.len())).explained(hints::steam::AWARDS_BAR.now(format!("{has} of {}", all.len())));
            ui.horizontal_wrapped(|ui| {
                let steam = &mut self.steam;
                search_field(ui, &mut steam.search, SEARCH_WIDTH, &hints::steam::AWARD_SEARCH);
                choice(ui, &mut steam.filter, AwardFilter::All, "All", Some(all.len())).explained(&hints::steam::AWARDS_ALL);
                choice(ui, &mut steam.filter, AwardFilter::ToGet, "To get", Some(all.len().saturating_sub(has))).explained(&hints::steam::AWARDS_TO_GET);
                choice(ui, &mut steam.filter, AwardFilter::Unlocked, "Unlocked", Some(has)).explained(&hints::steam::AWARDS_UNLOCKED);
                let chosen = order_hint(steam.order).name;
                let orders = picker("award_order").selected_text(chosen).show_ui(ui, |ui| {
                    for order in [AwardOrder::Nearest, AwardOrder::Easiest, AwardOrder::Rarest, AwardOrder::Name]
                    {
                        let hint = order_hint(order);
                        ui.selectable_value(&mut steam.order, order, hint.name).explained(hint);
                    }
                });
                orders.response.explained(hints::steam::AWARD_ORDER.now(chosen));
            });
            let shown = listed(all, self.steam.filter, self.steam.order, &self.steam.search);
            if shown.is_empty()
            {
                ui.label(theme::muted(ui, "No achievement is like that."));
            }
            for award in &shown
            {
                let picture = award.achievement.icon.as_deref().and_then(|path| return self.thumbnails.get_or_load(ui.ctx(), path));
                let is_revealed = self.steam.revealed.contains(&award.achievement.id);
                asked = award_row(ui, award, picture, is_revealed, &game.history).or(asked.take());
            }
        });
        match asked
        {
            Some(Asked::Reveal(id)) =>
            {
                self.steam.revealed.insert(id);
            }
            Some(Asked::List(categories)) =>
            {
                self.completion.list_categories(categories);
                self.tab = UiTab::Completion;
            }
            Some(Asked::OnMap(category)) =>
            {
                self.map_panel.show_alone(vec![category], true);
                self.tab = UiTab::Map;
            }
            None => {}
        }
    }
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn achievement(id: &str, unlocked_unix: Option<u64>, global_percent: Option<f64>) -> Achievement
    {
        return Achievement {
            id: id.to_string(),
            name: format!("Award {id}"),
            unlocked: unlocked_unix.is_some(),
            unlocked_unix,
            global_percent,
            ..Achievement::default()
        };
    }

    fn standing(id: &str, done: u64, needed: u64) -> AchievementStanding
    {
        return AchievementStanding { id: id.to_string(), done, needed, unknown: 0, what: "jumps".to_string(), left: Vec::new(), also: None };
    }

    #[test]
    fn the_nearest_to_get_comes_first_and_the_newest_of_those_unlocked()
    {
        let mut game = SteamGame::default();
        game.app.achievements = vec![
            achievement("old", Some(100), Some(90.0)),
            achievement("far", None, Some(2.5)),
            achievement("new", Some(200), None),
            achievement("near", None, Some(30.0)),
            achievement("untold", None, Some(50.0)),
        ];
        let standings = [standing("far", 1, 50), standing("near", 45, 50)];
        let ids = |filter: AwardFilter, order: AwardOrder, search: &str| -> Vec<String> {
            return listed(awards(&game, &standings, None), filter, order, search).iter().map(|award| return award.achievement.id.clone()).collect();
        };
        assert_eq!(ids(AwardFilter::All, AwardOrder::Nearest, ""), ["near", "far", "untold", "new", "old"]);
        assert_eq!(ids(AwardFilter::ToGet, AwardOrder::Easiest, ""), ["untold", "near", "far"]);
        assert_eq!(ids(AwardFilter::All, AwardOrder::Rarest, ""), ["far", "near", "untold", "old", "new"], "what nothing is known of stands last");
        assert_eq!(ids(AwardFilter::Unlocked, AwardOrder::Name, " AWARD n"), ["new"]);
    }

    #[test]
    fn a_hidden_one_is_not_found_by_its_words()
    {
        let mut game = SteamGame::default();
        let mut hidden = achievement("end", None, None);
        hidden.hidden = true;
        game.app.achievements = vec![hidden];
        assert!(listed(awards(&game, &[], None), AwardFilter::All, AwardOrder::Nearest, "award").is_empty());
        assert_eq!(listed(awards(&game, &[], None), AwardFilter::All, AwardOrder::Nearest, "").len(), 1);
    }
}
