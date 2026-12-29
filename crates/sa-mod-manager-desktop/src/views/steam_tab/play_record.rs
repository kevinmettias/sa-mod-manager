//! What the record of the game holds: each time it was played, with the
//! achievements of that time, and what else changed at Steam.

use eframe::egui;
use super::super::compact_text::{Piece, as_sentence};
use super::super::completion_tab::session_list::{Asked, PlayedTime, brought_in_words, lines_of_session, session_commands, told_line};
use super::super::hint::{Explained, Said};
use super::super::hints;
use super::super::icons::Icon;
use super::super::moments::{lasting, moment_named, when};
use super::super::page_parts::{ListLine, LongList, counted, list_lines, titled_card};
use super::super::super::window::Checklist;
use crate::theme::{self, colors};
use std::collections::BTreeMap;
use crate::workspace::SessionProgress;
use crate::workspace::steam_play::{Change, Event, PlaySession, SteamHistory};

const FIRST_SESSIONS: usize = 6;
const FIRST_CHANGES: usize = 6;
/// So many mods of a session are named. Somebody who plays with a hundred knows the rest.
const MODS_NAMED: usize = 12;
const SECONDS_PER_MINUTE: u64 = 60;

/// The times the game ran, with all that is known of them.
pub(super) struct PlayRecord<'a>
{
    pub(super) history: &'a SteamHistory,
    /// The name of each profile there is.
    pub(super) labels: &'a BTreeMap<String, String>,
    /// What the saves tell of a time.
    pub(super) sessions: &'a [SessionProgress],
    pub(super) checklist: Option<&'a Checklist>,
    pub(super) title_of_mod: &'a dyn Fn(&str) -> String,
}

impl PlayRecord<'_>
{
    /// Each time the game ran, the last one first. The times with only the manager's
    /// window are none. Returns what somebody wants to see of one.
    pub(super) fn sessions_card(&self, ui: &mut egui::Ui) -> Option<(Asked, &SessionProgress)>
    {
        let count = self.history.plays().count();
        if count == 0
        {
            return None;
        }
        return titled_card(ui, Icon::Play, &hints::steam::SESSIONS, |ui| {
            let mut asked = None;
            let list = LongList::new(ui, "steam_sessions", [count, FIRST_SESSIONS]);
            ui.scope(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                for session in self.history.plays().rev().take(list.shown(ui))
                {
                    asked = self.session_line(ui, session).or(asked);
                }
            });
            list.more_button(ui);
            return asked;
        });
    }

    fn session_line(&self, ui: &mut egui::Ui, session: &PlaySession) -> Option<(Asked, &SessionProgress)>
    {
        let awards = self.history.unlocked_in(session);
        let awards: Vec<&str> = awards.iter().map(|(_, name, _)| return *name).collect();
        let began_then = |progress: &&SessionProgress| return progress.time.is_some_and(|time| return time.started_unix == session.started_unix);
        let brought = self.sessions.iter().find(began_then);
        let time = [moment_named(session.started_unix), lasting(session.seconds())];
        let told = told_of(session, self.labels, &awards, brought);
        let said = told.iter().map(|part| return as_sentence(&part.words)).collect::<Vec<_>>().join("\n");
        let row = PlayedTime {
            time: &time,
            brought: self.checklist.zip(brought),
            icon: if session.failed == Some(true) { Icon::Warning } else if awards.is_empty() { Icon::Clock } else { Icon::Award },
            below: pieces(ui, told),
        };
        let mut asked = None;
        let knows_more = brought.is_some() || !awards.is_empty() || session.mods.as_ref().is_some_and(|mods| return !mods.is_empty());
        let row = if knows_more
        {
            row.show_fold(ui, ("steam_session", session.started_unix), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                self.whole_session(ui, session, &awards, brought);
                asked = brought.and_then(|progress| {
                    let has_map = self.checklist.is_some_and(|checklist| return !checklist.mapped.is_empty());
                    return session_commands(ui, progress, has_map).map(|asked| return (asked, progress));
                });
            })
        }
        else
        {
            row.show_still(ui)
        };
        let hint = if knows_more { &hints::steam::SESSION } else { &hints::steam::BARE_SESSION };
        row.explained(hint.named(time.join(", ")).about(said));
        return asked;
    }

    /// What opens: what was done, the achievements, and with which mods.
    fn whole_session(&self, ui: &mut egui::Ui, session: &PlaySession, awards: &[&str], brought: Option<&SessionProgress>)
    {
        if let Some(progress) = brought
        {
            lines_of_session(ui, progress);
        }
        if !awards.is_empty()
        {
            let count = counted(awards.len(), "achievement", "achievements");
            told_line(ui, &count, &awards.join(", "), hints::steam::SESSION_AWARDS.named(count.as_str()));
        }
        if let Some(mods) = session.mods.as_ref().filter(|mods| return !mods.is_empty())
        {
            let count = counted(mods.len(), "mod", "mods");
            let names: Vec<String> = mods.iter().take(MODS_NAMED).map(|id| return (self.title_of_mod)(id)).collect();
            let rest = mods.len().saturating_sub(names.len());
            let more = if rest == 0 { String::new() } else { format!(" and {rest} more") };
            told_line(ui, &count, &format!("{}{more}", names.join(", ")), Said::from(&hints::steam::SESSION_MODS));
        }
    }
}

/// Something that is said of a session in its line.
struct Told
{
    words: String,
    /// The same where there is no room for all of it.
    shorter: Option<String>,
    is_bad: bool,
}

impl Told
{
    fn new(words: impl Into<String>) -> Self
    {
        return Self { words: words.into(), shorter: None, is_bad: false };
    }
}

/// `Oysters, 2 achievements, Main with 12 mods`, what matters most first. The profile
/// goes by its name in `labels`.
fn told_of(session: &PlaySession, labels: &BTreeMap<String, String>, awards: &[&str], brought: Option<&SessionProgress>) -> Vec<Told>
{
    let mut parts = Vec::new();
    if session.failed == Some(true)
    {
        parts.push(Told { is_bad: true, ..Told::new("Ended with an error") });
    }
    parts.extend(brought.map(|progress| return Told::new(brought_in_words(progress))));
    match awards
    {
        [] => {}
        [one] => parts.push(Told { shorter: Some("1 achievement".to_string()), ..Told::new(format!("Unlocked “{one}”")) }),
        more => parts.push(Told::new(format!("{} achievements", more.len()))),
    }
    match (&session.profile, session.without_mods)
    {
        (_, true) => parts.push(Told::new("Without mods")),
        (Some(profile), false) =>
        {
            let label = labels.get(profile).unwrap_or(profile);
            let mods = session.mods.as_ref().map(|mods| return format!(" with {}", counted(mods.len(), "mod", "mods")));
            parts.push(Told { shorter: Some(label.clone()), ..Told::new(format!("{label}{}", mods.unwrap_or_default())) });
        }
        (None, false) if session.through_manager == Some(false) => parts.push(Told::new("Started outside the manager")),
        (None, false) if session.through_manager == Some(true) => parts.push(Told::new("Started with the manager")),
        (None, false) => {}
    }
    if parts.is_empty()
    {
        parts.push(Told::new("Only the time is known"));
    }
    return parts;
}

fn pieces(ui: &egui::Ui, told: Vec<Told>) -> Vec<Piece>
{
    let (font, colors) = (egui::FontId::proportional(theme::SMALL_SIZE), colors(ui));
    return told
        .into_iter()
        .map(|part| {
            let piece = Piece::new(part.words, &font, if part.is_bad { colors.danger } else { colors.muted });
            return match part.shorter
            {
                Some(shorter) => piece.or_shorter(shorter),
                None => piece,
            };
        })
        .collect();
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
        let words = |session: &PlaySession, awards: &[&str]| {
            let told = told_of(session, &labels, awards, None);
            return told.into_iter().map(|part| return part.words).collect::<Vec<_>>().join(", ");
        };
        assert_eq!(words(&session, &[]), "Only the time is known");
        session.through_manager = Some(false);
        assert_eq!(words(&session, &[]), "Started outside the manager");
        session.profile = Some("main".to_string());
        session.mods = Some(vec!["a".to_string(), "b".to_string()]);
        assert_eq!(words(&session, &["Low Point"]), "Unlocked “Low Point”, My own with 2 mods");
        session.profile = Some("gone".to_string());
        assert_eq!(words(&session, &[]), "gone with 2 mods", "a profile that is no more keeps its name");
        (session.without_mods, session.failed) = (true, Some(true));
        assert_eq!(words(&session, &["a", "b"]), "Ended with an error, 2 achievements, Without mods");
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
