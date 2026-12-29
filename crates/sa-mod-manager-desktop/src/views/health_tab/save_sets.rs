//! Save sets: which saves the open profile plays on, the sets that keep saves apart from the
//! others, every state that one of them had, and the games that were played on them.

use eframe::egui;
use std::path::PathBuf;
use super::super::chips::badge;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, icon_button, labeled_button};
use super::super::moments::ago;
use super::super::page_parts::{ListLine, counted, fold_card, list_lines, text_field};
use super::super::super::window::ManagerWindow;
use super::{MEDIUM_FIELD_WIDTH, SaveSetIndex, diff_save_revisions, read_save_set_index};
use crate::prelude::SaveSetSummary;
use crate::theme::{self, colors};

mod past_games;
mod states;

/// What somebody asked for in this card. It is done once the card is drawn.
enum SetWish
{
    ReadAgain,
    Create,
    /// Keep the saves that the game has now in the set of the profile.
    KeepNow,
    /// Play on the saves of the game itself, on no set.
    PlayOnTheGames,
    PlayOn(String),
    /// Show the states of this set, or fold them away.
    TurnStates(String),
    Compare { from: String, to: String },
    EndCompare,
    Import(String),
    Link { set: String, state: String },
    Unlink { set: String, state: String, provider: String, path: PathBuf },
    Recover,
}

impl ManagerWindow
{
    pub(in crate::views) fn health_save_sets_panel(&mut self, ui: &mut egui::Ui)
    {
        let sets = self.save_panel.sets.clone();
        let own = self.selected_profile_save_set();
        let about = match (sets.len(), &own)
        {
            (0, _) => "Saves kept apart from the others, with every state they had".to_string(),
            (count, Some(own)) => format!("{}, this profile plays on {own}", counted(count, "set", "sets")),
            (count, None) => format!("{}, this profile plays on the game's own saves", counted(count, "set", "sets")),
        };
        let mut wish = None;
        fold_card(Icon::Saves, &hints::health::SAVE_SETS, &about).keyed("save_sets").show(ui, |ui| {
            self.played_on(ui, own.as_deref(), &mut wish);
            heading(ui, &hints::health::SETS);
            self.set_list(ui, &sets, own.as_deref(), &mut wish);
            self.new_set(ui, &mut wish);
            past_games::past_games(ui, &self.save_panel.sessions, &mut wish);
        });
        if let Some(wish) = wish
        {
            self.follow_set_wish(wish);
        }
    }

    /// The saves that the open profile plays on.
    fn played_on(&self, ui: &mut egui::Ui, own: Option<&str>, wish: &mut Option<SetWish>)
    {
        let profile = self.profile_label(&self.selected_profile);
        let (title, told) = match own
        {
            Some(own) => (own, format!("{profile} plays on this set: its saves are put in place before the game starts, and kept when it closes")),
            None => ("The game's own saves", format!("{profile} plays on the saves in the game's folder, and on no set")),
        };
        let line = ListLine { icon: Icon::Play, color: colors(ui).accent, title, told: &told, is_chosen: true };
        let response = line.show(ui, |ui| {
            if own.is_none()
            {
                return;
            }
            let own_saves = &hints::health::PLAY_ON_OWN;
            if labeled_button(ui, Icon::Undo, own_saves.name, Weight::Plain).explained(own_saves).clicked()
            {
                *wish = Some(SetWish::PlayOnTheGames);
            }
            let keep = &hints::health::KEEP_NOW;
            if labeled_button(ui, Icon::Saves, keep.name, Weight::Plain).explained(keep).clicked()
            {
                *wish = Some(SetWish::KeepNow);
            }
        });
        response.explained(hints::health::BOUND_SET.now(told));
    }

    fn set_list(&mut self, ui: &mut egui::Ui, sets: &[SaveSetSummary], own: Option<&str>, wish: &mut Option<SetWish>)
    {
        if sets.is_empty()
        {
            super::super::page_parts::told(ui, "There is none yet. A set is for a second game beside yours: its saves never mix with the others.");
            return;
        }
        list_lines(ui, |ui| {
            for set in sets
            {
                let is_own = own == Some(set.name.as_str());
                let is_open = self.save_panel.detail.as_ref().is_some_and(|open| return open.name == set.name);
                set_line(ui, set, [is_own, is_open], wish);
                if is_open
                {
                    states::state_list(ui, &mut self.save_panel, &mut self.inputs, wish);
                }
            }
        });
    }

    /// The field and the button that make a new set of the saves that the game has.
    fn new_set(&mut self, ui: &mut egui::Ui, wish: &mut Option<SetWish>)
    {
        ui.horizontal(|ui| {
            let field = text_field(&mut self.inputs.save.new_set).hint_text("Name of a new set").desired_width(MEDIUM_FIELD_WIDTH);
            ui.add(field).explained(&hints::health::SET_NAME);
            let is_named = !self.inputs.save.new_set.trim().is_empty();
            let why_not = if is_named { "" } else { "Type a name for the new set first" };
            let button = ui.add_enabled_ui(is_named, |ui| return labeled_button(ui, Icon::Plus, hints::health::SET_CREATE.name, Weight::Plain)).inner;
            if button.explained(hints::health::SET_CREATE.refused(why_not)).clicked()
            {
                *wish = Some(SetWish::Create);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, Icon::Reload, &hints::health::SETS_READ).clicked()
                {
                    *wish = Some(SetWish::ReadAgain);
                }
            });
        });
    }

    fn follow_set_wish(&mut self, wish: SetWish)
    {
        match wish
        {
            SetWish::ReadAgain => self.refresh_save_sessions(),
            SetWish::Create => self.create_save_set_from_live(),
            SetWish::KeepNow => self.capture_bound_save_set(),
            SetWish::PlayOnTheGames => self.unbind_save_set(),
            SetWish::PlayOn(set) => self.bind_save_set(&set),
            SetWish::TurnStates(set) =>
            {
                if self.save_panel.detail.as_ref().is_some_and(|open| return open.name == set)
                {
                    self.save_panel.detail = None;
                    self.save_panel.diff_report = None;
                    return;
                }
                match read_save_set_index(&self.game_root(), &set)
                {
                    Ok(index) => self.show_save_set_index(index),
                    Err(err) => self.record_error(err),
                }
            }
            SetWish::Compare { from, to } => self.compare_states(from, to),
            SetWish::EndCompare => self.save_panel.diff_report = None,
            SetWish::Import(set) => self.import_snapshot_from_ui(&set),
            SetWish::Link { set, state } => self.link_artifact_from_ui(&set, &state),
            SetWish::Unlink { set, state, provider, path } => self.unlink_artifact_from_ui(&set, &state, &provider, &path),
            SetWish::Recover => self.request_recover_save_sessions(),
        }
    }

    fn compare_states(&mut self, from: String, to: String)
    {
        let Some(set) = self.save_panel.detail.as_ref().map(|open| return open.name.clone()) else
        {
            return;
        };
        match diff_save_revisions(&self.game_root(), &set, &from, &to)
        {
            Ok(diff) => self.save_panel.diff_report = Some(diff),
            Err(err) => self.record_error(err),
        }
        (self.save_panel.diff_from, self.save_panel.diff_to) = (Some(from), Some(to));
    }

    pub(in crate::views) fn show_save_set_index(&mut self, index: SaveSetIndex)
    {
        self.save_panel.linked_state = index.active.clone().or_else(|| return index.revisions.last().map(|state| return state.id.clone()));
        self.save_panel.detail = Some(index);
        self.save_panel.diff_report = None;
        self.last_error = None;
    }
}

/// One set: its name, how many states it has, and what can be done with it.
fn set_line(ui: &mut egui::Ui, set: &SaveSetSummary, [is_own, is_open]: [bool; 2], wish: &mut Option<SetWish>)
{
    let states = counted(set.revisions, "kept state", "kept states");
    let mut told = format!("{states}  \u{b7}  last changed {}", ago(set.updated_unix));
    if let Some(description) = &set.description
    {
        told = format!("{told}  \u{b7}  {description}");
    }
    let color = if is_own { colors(ui).accent } else { colors(ui).muted };
    let line = ListLine { icon: Icon::Saves, color, title: &set.name, told: &told, is_chosen: false };
    let mut is_on_badge = false;
    let response = line.show(ui, |ui| {
        let hint = if is_open { &hints::health::STATES_CLOSE } else { &hints::health::SET_STATES };
        if labeled_button(ui, if is_open { Icon::ChevronUp } else { Icon::ChevronDown }, hint.name, Weight::Plain).explained(hint).clicked()
        {
            *wish = Some(SetWish::TurnStates(set.name.clone()));
        }
        if is_own
        {
            is_on_badge = badge(ui, "This profile's", color).explained(&hints::health::SET_IS_OURS).contains_pointer();
        }
        else if labeled_button(ui, Icon::Play, hints::health::PLAY_ON_SET.name, Weight::Plain).explained(&hints::health::PLAY_ON_SET).clicked()
        {
            *wish = Some(SetWish::PlayOn(set.name.clone()));
        }
    });
    // Of two hints for one place the first would never be seen.
    if !is_on_badge
    {
        response.explained(hints::health::SAVE_SET.named(&set.name).now(&told));
    }
}

fn heading(ui: &mut egui::Ui, hint: &'static super::super::hint::Hint)
{
    ui.add_space(2.0);
    ui.label(theme::strong(ui, hint.name, theme::SMALL_SIZE).color(colors(ui).muted)).explained(hint);
}

#[cfg(test)]
mod tests;
