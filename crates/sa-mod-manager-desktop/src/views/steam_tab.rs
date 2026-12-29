//! What Steam knows about the game: how long it was played and when, its
//! achievements and how far the open save is with them, what is installed, and
//! the pages about it on the web.

use eframe::egui;
use std::collections::BTreeMap;
use std::sync::Arc;
use super::cards::card;
use super::hint::{Explained, Said};
use super::hints;
use super::icons::{Icon, Weight, icon_button, labeled_button};
use super::moments::{ago, lasting, when};
use super::completion_tab::session_list::Asked;
use super::page_columns::{PageColumn, columns_from};
use super::page_parts::{Figure, figure_tiles, notice, page_head, thousands};
use super::super::state::UiTab;
use super::super::window::ManagerWindow;
use crate::prelude::unix_now;
use crate::theme::{self, colors};
use crate::workspace::steam_play::{PlaySession, SteamGame, SteamHistory};

mod award_list;
mod award_row;
mod installed;
mod play_months;
mod play_record;
mod web_links;

const SECONDS_PER_MINUTE: u64 = 60;
const TWO_WEEKS: u64 = 14 * 24 * 60 * SECONDS_PER_MINUTE;

/// How long after a program ended Steam may write down that it did.
const SLACK_SECONDS: u64 = 120;

/// The least a column takes. Its lines are cut where they do not fit, so two of them
/// stand beside each other in a window of half a screen as well.
const LEAST_COLUMN: f32 = 440.0;

/// The achievements are what the page of a game with some is mostly about.
const AWARDS_SHARE: f32 = 0.62;

/// Of a game without any it is when it was played.
const PLAYS_SHARE: f32 = 0.6;

impl ManagerWindow
{
    /// Look at Steam's files for the open game: once, and again while its page is
    /// open or the game runs. Says which achievements were unlocked meanwhile.
    pub(super) fn watch_steam(&mut self, context: &egui::Context)
    {
        let root = self.game_root();
        let is_watching = self.tab == UiTab::Steam || self.is_game_running();
        self.steam.follow(context, &root, is_watching);
        if !self.steam.just_unlocked.is_empty()
        {
            let names = std::mem::take(&mut self.steam.just_unlocked);
            self.status = format!("Achievement unlocked: {}", names.join(", "));
        }
    }

    pub(super) fn steam_panel(&mut self, ui: &mut egui::Ui)
    {
        let root = self.game_root();
        self.completion.follow(ui.ctx(), &self.save_source, &root);
        let Some(game) = self.steam.shown.clone() else
        {
            self.without_steam(ui);
            return;
        };
        let standings = self.steam.standings(self.completion.checklist.as_ref(), self.completion.reads);
        self.steam_head(ui, &game);
        for problem in self.steam.error.iter().chain(&game.problems)
        {
            notice(ui, Icon::Warning, colors(ui).warning, problem).explained(&hints::steam::STEAM_PROBLEM);
        }
        figure_tiles(ui, &figures(&game, unix_now()));
        if let Some(text) = counted_besides(&game)
        {
            play_record::note(ui, &text).explained(&hints::steam::STEAM_COUNTS);
        }
        let (awards, beside) = (&game, &game);
        if game.app.achievements.is_empty()
        {
            columns_from(LEAST_COLUMN, ui, self, [
                PageColumn::new(PLAYS_SHARE, |window, ui| window.plays_at_steam(ui, beside)),
                PageColumn::new(1.0 - PLAYS_SHARE, |window, ui| {
                    about_the_game(ui, beside);
                    window.award_card(ui, awards, &standings);
                }),
            ]);
            return;
        }
        columns_from(LEAST_COLUMN, ui, self, [
            PageColumn::new(AWARDS_SHARE, |window, ui| window.award_card(ui, awards, &standings)),
            PageColumn::new(1.0 - AWARDS_SHARE, |window, ui| {
                window.plays_at_steam(ui, beside);
                about_the_game(ui, beside);
            }),
        ]);
    }

    /// When the game was played: by month, and each time with what it brought.
    fn plays_at_steam(&mut self, ui: &mut egui::Ui, game: &SteamGame)
    {
        play_months::play_card(ui, &game.days);
        let sessions = self.play_sessions();
        // The plays name their profile as the rest of the window does.
        let labels: BTreeMap<String, String> = self.state.profiles.iter().map(|profile| return (profile.clone(), self.profile_label(profile))).collect();
        let record = play_record::PlayRecord {
            history: &game.history,
            labels: &labels,
            sessions: &sessions,
            checklist: self.completion.checklist.as_ref(),
            title_of_mod: &|id| return self.title_of_mod(id),
        };
        match record.sessions_card(ui)
        {
            Some((Asked::OnMap, session)) =>
            {
                self.map_panel.open_session(session.first_unix);
                self.tab = UiTab::Map;
            }
            Some((Asked::Since, session)) =>
            {
                self.completion.since.choose(session.before.clone());
                self.tab = UiTab::Completion;
            }
            None => {}
        }
    }

    /// The page of a game that Steam knows nothing about, or has not told yet.
    fn without_steam(&mut self, ui: &mut egui::Ui)
    {
        page_head(ui, &hints::window::PAGE_STEAM, "Play time, achievements and what Steam keeps about the game", |_| {});
        card(ui, |ui| {
            match &self.steam.error
            {
                Some(error) => ui.label(format!("Steam's files could not be read: {error}")).explained(&hints::steam::STEAM_PROBLEM),
                None if self.steam.has_answer =>
                {
                    ui.label("This game is in none of Steam's libraries, so Steam keeps nothing about it.").explained(&hints::steam::NOT_AT_STEAM)
                }
                None => ui.horizontal(|ui| {
                    let turning = ui.spinner();
                    let words = ui.label(theme::muted(ui, "Reading what Steam keeps about the game..."));
                    return turning.union(words).explained(&hints::window::WORK_DONE_NOW);
                }).inner,
            };
        });
    }

    fn steam_head(&mut self, ui: &mut egui::Ui, game: &Arc<SteamGame>)
    {
        let title = game.app.name.as_deref().unwrap_or("Steam");
        let mut told = format!("App {} at Steam", game.app.app_id);
        if let Some(build) = game.app.install.as_ref().and_then(|install| return install.build_id)
        {
            told.push_str(&format!(", build {build}"));
        }
        let steam = &mut self.steam;
        page_head(ui, hints::steam::GAME_AT_STEAM.named(title), &told, |ui| {
            if icon_button(ui, Icon::Reload, &hints::steam::READ_STEAM_FILES).clicked()
            {
                steam.read_again(false);
            }
            if steam.is_loading()
            {
                ui.spinner().explained(hints::window::WORK_DONE_NOW.now("What Steam keeps about the game is being read"));
            }
            let is_asking = steam.is_asking_online();
            let ask = ui.add_enabled_ui(!is_asking, |ui| return labeled_button(ui, Icon::Link, "Ask Steam online", Weight::Plain)).inner;
            let last_time = game.online.as_ref().map(|online| return format!("Asked last: {}", when(online.asked_unix))).unwrap_or_default();
            let hint = hints::steam::ASK_STEAM_ONLINE.now(last_time).refused(if is_asking { "Steam is being asked already" } else { "" });
            if ask.explained(hint).clicked()
            {
                steam.read_again(true);
            }
        });
    }
}

/// Whether the game has no achievements at all. Steam fetches the list of them when it
/// starts a game, so one that was played and has no list has none.
fn has_no_awards(game: &SteamGame) -> bool
{
    let was_played = game.app.played.as_ref().and_then(|played| return played.minutes).is_some_and(|minutes| return minutes > 0);
    return was_played && game.app.achievements.is_empty();
}

/// What else Steam keeps about it.
fn about_the_game(ui: &mut egui::Ui, game: &SteamGame)
{
    play_record::changes_card(ui, &game.history);
    installed::installed_card(ui, &game.app);
    web_links::web_card(ui, game);
}

/// Steam counts the time with only the manager open as well, when it was opened
/// through Steam.
fn counted_besides(game: &SteamGame) -> Option<String>
{
    let whole = game.app.played.as_ref()?.minutes?;
    let length = |minutes: u64| return lasting(minutes.saturating_mul(SECONDS_PER_MINUTE));
    return (game.manager_minutes > 0).then(|| {
        return format!("Steam itself counts {}: for {} of it only this manager was open, and no game.", length(whole), length(game.manager_minutes));
    });
}

/// When the game itself ran last. Steam's own date is that of the manager's
/// window where that was opened after it.
fn last_play(steam_says: u64, history: &SteamHistory) -> u64
{
    let is_the_manager = history.sessions.iter().any(|session| {
        return !session.is_play() && session.started_unix <= steam_says && steam_says <= session.ended_unix.saturating_add(SLACK_SECONDS);
    });
    let last = history.plays().next_back().map(|session| return session.ended_unix);
    return last.filter(|_| return is_the_manager).unwrap_or(steam_says);
}

/// The figures over the page: what one looks for first.
fn figures(game: &SteamGame, now: u64) -> Vec<Figure<'static>>
{
    let mut figures = Vec::new();
    if let Some(played) = &game.app.played
    {
        let length = |minutes: u64| return lasting(minutes.saturating_mul(SECONDS_PER_MINUTE));
        if let Some(minutes) = played.minutes
        {
            figures.push(Figure::new(&hints::steam::PLAYED, length(minutes.saturating_sub(game.manager_minutes))));
        }
        let since = now.saturating_sub(TWO_WEEKS);
        let of_the_manager = game.history.sessions.iter().filter(|session| return !session.is_play() && session.started_unix >= since);
        let besides = of_the_manager.map(PlaySession::seconds).sum::<u64>() / SECONDS_PER_MINUTE;
        let lately = played.minutes_two_weeks.saturating_sub(besides);
        figures.push(Figure::new(&hints::steam::TWO_WEEKS, if lately == 0 { "Nothing".to_string() } else { length(lately) }));
        if let Some(last) = played.last_played_unix
        {
            let last = last_play(last, &game.history);
            figures.push(Figure::new(Said::from(&hints::steam::LAST_PLAYED).about(when(last)), ago(last)));
        }
    }
    let awards = game.app.achievements.len();
    if awards > 0
    {
        figures.push(Figure::new(&hints::steam::ACHIEVED, format!("{} of {awards}", game.app.unlocked())));
    }
    if let Some((online, players)) = game.online.as_ref().and_then(|online| return online.players_now.map(|players| return (online, players)))
    {
        let asked = online.players_now_unix.map(|unix| return format!("Asked {}", when(unix))).unwrap_or_default();
        figures.push(Figure::new(Said::from(&hints::steam::PLAYERS_NOW).about(asked), thousands(usize::try_from(players).unwrap_or(usize::MAX))));
    }
    if !game.app.screenshots.is_empty()
    {
        figures.push(Figure::new(&hints::steam::SCREENSHOTS, game.app.screenshots.len()));
    }
    return figures;
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::workspace::steam_play::{Played, SteamApp, WhatRan};

    #[test]
    fn the_time_with_only_the_manager_open_is_no_play()
    {
        const NOW: u64 = 10_000_000;
        let session = |started_unix: u64, minutes: u64, what: WhatRan| {
            return PlaySession { started_unix, ended_unix: started_unix.saturating_add(minutes.saturating_mul(60)), what, ..PlaySession::default() };
        };
        let sessions = vec![session(1_000, 100, WhatRan::Game), session(NOW - 90_000, 60, WhatRan::Game), session(NOW - 3_000, 40, WhatRan::ManagerWindow)];
        let played = Played { minutes: Some(200), minutes_two_weeks: 100, last_played_unix: Some(NOW - 600), ..Played::default() };
        let game = SteamGame {
            app: SteamApp { played: Some(played), ..SteamApp::default() },
            history: SteamHistory { sessions, ..SteamHistory::default() },
            manager_minutes: 40,
            ..SteamGame::default()
        };
        assert_eq!(counted_besides(&game).as_deref(), Some("Steam itself counts 3 h 20 min: for 40 min of it only this manager was open, and no game."));
        assert_eq!(last_play(NOW - 600, &game.history), NOW - 90_000 + 3_600);
        assert_eq!(last_play(NOW - 590, &game.history), NOW - 90_000 + 3_600, "Steam writes it down a little later");
        assert_eq!(last_play(NOW + 5_000, &game.history), NOW + 5_000, "played since, elsewhere");
        let shown: Vec<String> = figures(&game, NOW).into_iter().take(2).map(|figure| return figure.value).collect();
        assert_eq!(shown, ["2 h 40 min", "1 h"]);
        assert!(has_no_awards(&game), "it was played, and there is no list of them");
        assert!(!has_no_awards(&SteamGame::default()), "Steam fetches the list with the first start");
        assert_eq!(counted_besides(&SteamGame { manager_minutes: 0, ..game }), None);
    }
}
