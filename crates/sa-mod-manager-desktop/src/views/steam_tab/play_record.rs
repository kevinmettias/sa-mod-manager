//! What the record of the game holds: each time it was played, with the
//! achievements of that time, and what else changed at Steam.

use eframe::egui;
use super::super::compact_text::as_sentence;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::super::moments::{lasting, when};
use super::super::page_parts::{ListLine, LongList, list_lines, titled_card};
use crate::theme::{self, colors};
use std::collections::BTreeMap;
use crate::workspace::steam_play::{Change, Event, PlaySession, SteamHistory};

const FIRST_SESSIONS: usize = 6;
const FIRST_CHANGES: usize = 6;
const SECONDS_PER_MINUTE: u64 = 60;

/// Each time the game ran. The times with only the manager's window are none.
pub(super) fn sessions_card(ui: &mut egui::Ui, history: &SteamHistory, labels: &BTreeMap<String, String>)
{
    let count = history.plays().count();
    if count == 0
    {
        return;
    }
    titled_card(ui, Icon::Play, &hints::steam::SESSIONS, |ui| {
        let list = LongList::new(ui, "steam_sessions", [count, FIRST_SESSIONS]);
        list_lines(ui, |ui| {
            for session in history.plays().rev().take(list.shown(ui))
            {
                let awards = history.unlocked_in(session);
                let names: Vec<&str> = awards.iter().map(|(_, name, _)| return *name).collect();
                let color = if session.failed == Some(true) { colors(ui).danger } else if names.is_empty() { colors(ui).muted } else { colors(ui).done };
                let title = format!("{} · {}", when(session.started_unix), lasting(session.seconds()));
                let told = session_in_words(session, labels, &names);
                let line = ListLine { icon: Icon::Clock, color, title: &title, told: &told, is_chosen: false };
                // One achievement is named in the line already.
                let unlocked = if names.len() > 1 { format!("\nUnlocked: {}", names.join(", ")) } else { String::new() };
                line.show(ui, |_| {}).explained(hints::steam::SESSION.named(title.as_str()).about(format!("{told}{unlocked}")));
            }
        });
        list.more_button(ui);
    });
}

/// `Main with 12 mods, 2 achievements`. The profile goes by its name in `labels`.
fn session_in_words(session: &PlaySession, labels: &BTreeMap<String, String>, awards: &[&str]) -> String
{
    let mut parts = Vec::new();
    match (&session.profile, session.without_mods)
    {
        (_, true) => parts.push("Without mods".to_string()),
        (Some(profile), false) =>
        {
            let mods = session.mods.as_ref().map(|mods| return if mods.len() == 1 { " with one mod".to_string() } else { format!(" with {} mods", mods.len()) });
            let label = labels.get(profile).unwrap_or(profile);
            parts.push(format!("Profile {label}{}", mods.unwrap_or_default()));
        }
        (None, false) if session.through_manager == Some(false) => parts.push("Started outside the manager".to_string()),
        (None, false) if session.through_manager == Some(true) => parts.push("Started with the manager".to_string()),
        (None, false) => {}
    }
    match awards
    {
        [] => {}
        [one] => parts.push(format!("unlocked “{one}”")),
        more => parts.push(format!("{} achievements", more.len())),
    }
    if session.failed == Some(true)
    {
        parts.push("ended with an error".to_string());
    }
    return parts.join(", ");
}

/// What changed besides the play time, which the sessions tell already.
pub(super) fn changes_card(ui: &mut egui::Ui, history: &SteamHistory)
{
    let told: Vec<(&Event, Icon, String)> = history.events.iter().rev().filter_map(|event| {
        return change_in_words(&event.what).map(|(icon, text)| return (event, icon, text));
    }).collect();
    if told.is_empty()
    {
        return;
    }
    titled_card(ui, Icon::Undo, &hints::steam::CHANGES, |ui| {
        let list = LongList::new(ui, "steam_changes", [told.len(), FIRST_CHANGES]);
        list_lines(ui, |ui| {
            for (event, icon, text) in told.iter().take(list.shown(ui))
            {
                let color = if matches!(event.what, Change::Unlocked { .. }) { colors(ui).done } else { colors(ui).muted };
                let moment = moment_of(event);
                let line = ListLine { icon: *icon, color, title: text, told: &moment, is_chosen: false };
                line.show(ui, |_| {}).explained(hints::steam::CHANGE.named(text).about(as_sentence(&moment)));
            }
        });
        list.more_button(ui);
    });
}

fn moment_of(event: &Event) -> String
{
    // Steam gives no time for it: it was noticed at a look.
    return if event.after_unix.is_some() { format!("noticed {}", when(event.unix)) } else { when(event.unix) };
}

fn change_in_words(change: &Change) -> Option<(Icon, String)>
{
    return Some(match change
    {
        Change::Played { .. } => return None,
        Change::Unlocked { name, .. } => (Icon::Award, format!("Unlocked “{name}”")),
        Change::Locked { achievement } => (Icon::Remove, format!("The achievement {achievement} was taken back")),
        Change::Build { from: Some(from), to } => (Icon::Import, format!("Build {to} replaced build {from}")),
        Change::Build { from: None, to } => (Icon::Import, format!("Build {to} was installed")),
        Change::Stat { name, from, to, .. } => (Icon::Telemetry, format!("{name}: {} to {}", figure(*from), figure(*to))),
        Change::Screenshots { more: 1 } => (Icon::Eye, "One new screenshot".to_string()),
        Change::Screenshots { more } => (Icon::Eye, format!("{more} new screenshots")),
    });
}

/// A figure of Steam's: whole numbers without a point.
fn figure(value: f64) -> String
{
    return if value.fract().abs() < f64::EPSILON { format!("{value:.0}") } else { format!("{value:.2}") };
}

/// The words under a card without sessions, for a game that was played.
pub(super) fn play_time_in_words(minutes: u64) -> String
{
    return lasting(minutes.saturating_mul(SECONDS_PER_MINUTE));
}

/// A quiet note, over the whole width.
pub(super) fn note(ui: &mut egui::Ui, text: &str) -> egui::Response
{
    return ui.add(egui::Label::new(theme::muted(ui, text)).wrap());
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_session_says_with_what_it_was_played_and_what_it_gave()
    {
        let mut session = PlaySession { started_unix: 100, ended_unix: 4000, ..PlaySession::default() };
        let labels = BTreeMap::from([("main".to_string(), "My own".to_string())]);
        let words = |session: &PlaySession, awards: &[&str]| return session_in_words(session, &labels, awards);
        assert_eq!(words(&session, &[]), "", "what is not known is not said");
        session.through_manager = Some(false);
        assert_eq!(words(&session, &[]), "Started outside the manager");
        session.profile = Some("main".to_string());
        session.mods = Some(vec!["a".to_string(), "b".to_string()]);
        assert_eq!(words(&session, &["Low Point"]), "Profile My own with 2 mods, unlocked “Low Point”");
        session.profile = Some("gone".to_string());
        assert_eq!(words(&session, &[]), "Profile gone with 2 mods", "a profile that is no more keeps its name");
        (session.without_mods, session.failed) = (true, Some(true));
        assert_eq!(words(&session, &["a", "b"]), "Without mods, 2 achievements, ended with an error");
    }

    #[test]
    fn changes_are_told_and_play_time_is_left_to_the_sessions()
    {
        let told = |change: &Change| return change_in_words(change).map(|(_, text)| return text);
        assert_eq!(told(&Change::Played { minutes: 5, total: 10 }), None);
        assert_eq!(told(&Change::Build { from: Some(1), to: 2 }).as_deref(), Some("Build 2 replaced build 1"));
        let stat = Change::Stat { stat: "k".to_string(), name: "Pigeons".to_string(), from: 3.0, to: 4.5 };
        assert_eq!(told(&stat).as_deref(), Some("Pigeons: 3 to 4.50"));
    }
}
