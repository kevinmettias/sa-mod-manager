//! What each time the game was played brought: a line for each, which opens to all
//! that was done in it.

use eframe::egui;
use super::ChecklistAction;
use super::group_cards::GroupSign;
use super::item_row::{ItemRow, sign_of_item, small_font};
use super::sections::When;
use super::since::{Group, in_short, turned};
use super::super::cards::{card, heading};
use super::super::compact_text::Piece;
use super::super::hint::{Explained, Hint, Said, hint_below, title_of_card};
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::moments::{lasting, moment_named, time_of};
use super::super::page_parts::{LongList, thousands};
use super::super::super::theme::{self, colors};
use super::super::super::window::{Checklist, SincePanelState};
use crate::capabilities::progress::MovedItem;
use crate::workspace::SessionProgress;

/// How many sessions are listed before somebody asks for all of them.
const FIRST_SESSIONS: usize = 3;

/// So many kinds are named in the short line. What does not fit there is left out.
const KINDS_NAMED: usize = 4;

/// A change of the game's percentage below this is none that its figures would show.
const LEAST_POINTS: f64 = 0.005;

/// What was done, by its kind, that of which there is the most first.
fn kinds_done(session: &SessionProgress) -> Vec<Group<'_>>
{
    let mut groups = turned(&session.changed, true);
    groups.sort_by_key(|group| return std::cmp::Reverse(group.items.len()));
    return groups;
}

/// `3 Oysters`, or the name of the only one.
fn kind_in_words(group: &Group<'_>) -> String
{
    return match group.items.as_slice()
    {
        [(_, name)] => (*name).to_string(),
        items => format!("{} {}", items.len(), group.category),
    };
}

/// All of it in a line: `3 Oysters, Gray Imports`.
pub(in crate::views) fn brought_in_words(session: &SessionProgress) -> String
{
    let done: Vec<String> = kinds_done(session).iter().take(KINDS_NAMED).map(kind_in_words).collect();
    if !done.is_empty()
    {
        return done.join(", ");
    }
    if session.before.is_none()
    {
        return "The first save there is".to_string();
    }
    let moved: Vec<&str> = session.moved.iter().take(KINDS_NAMED).map(|item| return item.name.as_str()).collect();
    return if moved.is_empty() { "Nothing new is done".to_string() } else { format!("Further along: {}", moved.join(", ")) };
}

/// `+7`, or nothing for a time that only brought something further along.
pub(in crate::views) fn gained_in_figures(session: &SessionProgress) -> Option<String>
{
    let done = session.done().count();
    return (done > 0).then(|| return format!("+{}", thousands(done)));
}

/// `+0.53%` of the game's own percentage.
pub(in crate::views) fn points_in_figures(session: &SessionProgress) -> Option<String>
{
    let points = session.game_points.filter(|points| return points.abs() >= LEAST_POINTS)?;
    return Some(format!("{points:+.2}%"));
}

/// The icon of what it brought the most of.
fn sign_of_session<'c>(checklist: &'c Checklist, session: &SessionProgress) -> Option<GroupSign<'c>>
{
    let done = kinds_done(session);
    let most = done.first().and_then(|group| return group.items.first().map(|(id, _)| return (group.category_id, *id)));
    let (category, id) = most.or_else(|| return session.moved.first().map(|item| return (item.category_id.as_str(), item.id.as_str())))?;
    return sign_of_item(checklist, category, id, When::Now);
}

/// When a session began, and how long it took: `Today, 18:28` and `25 min`.
pub(in crate::views) fn time_in_words(session: &SessionProgress) -> [String; 2]
{
    let length = match session.time
    {
        Some(time) if time.ended_unix.is_none() => "playing now".to_string(),
        Some(time) => time.lasted.map(lasting).unwrap_or_default(),
        None => String::new(),
    };
    return [moment_named(session.started_unix()), length];
}

/// One time that the game ran, for a page that lists them: also one without a save.
pub(in crate::views) struct PlayedTime<'a>
{
    /// When it began and how long it took.
    pub(in crate::views) time: &'a [String; 2],
    /// What its saves brought, where it has any.
    pub(in crate::views) brought: Option<(&'a Checklist, &'a SessionProgress)>,
    /// The mark of one that brought nothing by its saves.
    pub(in crate::views) icon: Icon,
    /// What is said below, what matters most first. What does not fit is left out.
    pub(in crate::views) below: Vec<Piece>,
}

impl<'a> PlayedTime<'a>
{
    fn row(self, ui: &egui::Ui) -> ItemRow<'a>
    {
        let [began, length] = self.time;
        let sign = self.brought.and_then(|(checklist, session)| return sign_of_session(checklist, session));
        return ItemRow {
            sign: Some(sign.unwrap_or(GroupSign::Icon(self.icon))),
            name: began,
            person: Some(length.as_str()).filter(|length| return !length.is_empty()),
            below: self.below,
            end: self.brought.and_then(|(_, session)| return gained_in_figures(session)).unwrap_or_default(),
            end_color: colors(ui).done,
            is_open: None,
        };
    }

    /// The row, which opens to `inside`.
    pub(in crate::views) fn show_fold(self, ui: &mut egui::Ui, key: impl std::hash::Hash, inside: impl FnOnce(&mut egui::Ui)) -> egui::Response
    {
        return self.row(ui).show_fold(ui, key, inside);
    }

    /// The row of a time of which nothing more is known: it opens to nothing.
    pub(in crate::views) fn show_still(self, ui: &mut egui::Ui) -> egui::Response
    {
        return self.row(ui).show_still(ui);
    }
}

/// The line of a session.
fn session_row<'a>(ui: &egui::Ui, checklist: &'a Checklist, session: &'a SessionProgress, time: &'a [String; 2]) -> ItemRow<'a>
{
    let below = vec![Piece::new(&brought_in_words(session), &small_font(), colors(ui).muted)];
    return PlayedTime { time, brought: Some((checklist, session)), icon: Icon::Clock, below }.row(ui);
}

/// One line of what opens: how many of a kind, and which.
pub(in crate::views) fn told_line(ui: &mut egui::Ui, kind: &str, names: &str, said: Said<'_>)
{
    ui.scope(|ui| {
        // No button stands in it, so it is as high as its words.
        ui.spacing_mut().interact_size.y = theme::SMALL_SIZE;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(6.0, 2.0);
            let kind = ui.label(theme::strong(ui, kind, theme::SMALL_SIZE));
            kind.union(ui.label(theme::muted(ui, names))).explained(said);
        });
    });
}

/// What somebody wants to see of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::views) enum Asked
{
    /// What changed since the save from before it.
    Since,
    /// Where it all was.
    OnMap,
}

/// Everything a session brought, a line for each kind of thing.
pub(in crate::views) fn lines_of_session(ui: &mut egui::Ui, session: &SessionProgress)
{
    for group in kinds_done(session)
    {
        let kind = kind_in_words(&group);
        let names = if group.items.len() == 1 { group.category.to_string() } else { in_short(&group.items) };
        told_line(ui, &kind, &names, hints::story::SESSION_DONE.named(kind.as_str()));
    }
    for item in &session.moved
    {
        told_line(ui, &item.name, &MovedItem::in_words(item), hints::story::SESSION_MOVED.named(item.name.as_str()));
    }
    if let Some(points) = points_in_figures(session)
    {
        told_line(ui, hints::story::SESSION_POINTS.name, &points, Said::from(&hints::story::SESSION_POINTS));
    }
    let saves = if session.saves == 1 { "One save".to_string() } else { format!("{} saves, the last", session.saves) };
    let at = time_of(session.last_unix).map(|time| return format!(" at {time}")).unwrap_or_default();
    ui.label(theme::muted(ui, format!("{saves}{at}"))).explained(&hints::story::SESSION_SAVES);
}

/// What one can do with a session.
pub(in crate::views) fn session_commands(ui: &mut egui::Ui, session: &SessionProgress, has_map: bool) -> Option<Asked>
{
    let mut asked = None;
    let has_places = has_map && (session.done().next().is_some() || !session.moved.is_empty());
    if session.before.is_none() && !has_places
    {
        return None;
    }
    ui.add_space(2.0);
    ui.horizontal_wrapped(|ui| {
        if has_places
            && labeled_button(ui, Icon::Map, "Show on the map", Weight::Plain).explained(&hints::story::SESSION_ON_MAP).clicked()
        {
            asked = Some(Asked::OnMap);
        }
        if session.before.is_some()
            && labeled_button(ui, Icon::Clock, "What changed since", Weight::Plain).explained(&hints::story::SINCE_SESSION).clicked()
        {
            asked = Some(Asked::Since);
        }
    });
    ui.add_space(4.0);
    return asked;
}

/// Both of it.
fn whole_session(ui: &mut egui::Ui, session: &SessionProgress, has_map: bool) -> Option<Asked>
{
    ui.spacing_mut().item_spacing.y = 4.0;
    lines_of_session(ui, session);
    return session_commands(ui, session, has_map);
}

/// The card with every session that has a save, the last one first.
pub(super) fn sessions_card(ui: &mut egui::Ui, checklist: &Checklist, sessions: &[SessionProgress], since: &mut SincePanelState) -> Option<ChecklistAction>
{
    let mut action = None;
    // One time alone has nothing before it that it could be held against.
    if sessions.len() < 2
    {
        return None;
    }
    card(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.horizontal(|ui| heading(ui, Icon::Play, &hints::story::SESSIONS));
        let list = LongList::new(ui, "play_sessions", [sessions.len(), FIRST_SESSIONS]);
        for session in sessions.iter().rev().take(list.shown(ui))
        {
            let time = time_in_words(session);
            let mut asked = None;
            let row = session_row(ui, checklist, session, &time);
            let has_map = !checklist.mapped.is_empty();
            let row = row.show_fold(ui, ("play_session", session.first_unix), |ui| asked = whole_session(ui, session, has_map));
            row.explained_by(|ui| about_session(ui, session, &hints::story::SESSION));
            match asked
            {
                Some(Asked::Since) => since.choose(session.before.clone()),
                Some(Asked::OnMap) => action = Some(ChecklistAction::ShowSessionOnMap(session.first_unix)),
                None => {}
            }
        }
        list.more_button(ui);
    });
    return action;
}

/// The last few sessions, for a page that only names them. Returns whether one was clicked.
pub(super) fn last_sessions(ui: &mut egui::Ui, checklist: &Checklist, sessions: &[SessionProgress], most: usize) -> bool
{
    let mut is_clicked = false;
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for session in sessions.iter().rev().take(most)
        {
            let time = time_in_words(session);
            let row = session_row(ui, checklist, session, &time).show(ui);
            is_clicked |= row.explained_by(|ui| about_session(ui, session, &hints::story::LAST_SESSION)).clicked();
        }
    });
    return is_clicked;
}

/// The card of a row: when the session was, what it brought, and what a click does.
fn about_session(ui: &mut egui::Ui, session: &SessionProgress, hint: &Hint)
{
    let time = time_in_words(session);
    let told: Vec<&str> = time.iter().map(String::as_str).filter(|part| return !part.is_empty()).collect();
    title_of_card(ui, &told.join(", "));
    session_hint(ui, session);
    hint_below(ui, hint);
}

/// What a session brought, for the pointer on it.
pub(in crate::views) fn session_hint(ui: &mut egui::Ui, session: &SessionProgress)
{
    for group in kinds_done(session)
    {
        ui.label(kind_in_words(&group));
    }
    for item in &session.moved
    {
        ui.label(theme::muted(ui, format!("{}  {}", item.name, item.in_words())));
    }
    if let Some(points) = points_in_figures(session)
    {
        ui.label(theme::muted(ui, format!("{points} of the game's percentage")));
    }
}

#[cfg(test)]
mod tests
{
    use super::*;
    use crate::capabilities::progress::ChangedItem;

    fn done(category: &str, name: &str) -> ChangedItem
    {
        return ChangedItem { category_id: category.to_lowercase(), category: category.to_string(), id: name.to_string(), name: name.to_string(), is_done: true };
    }

    fn session(changed: Vec<ChangedItem>, game_points: Option<f64>) -> SessionProgress
    {
        let before = Some(std::path::PathBuf::from("a save").into());
        return SessionProgress { time: None, first_unix: 10, last_unix: 20, saves: 1, before, changed, moved: Vec::new(), game_points };
    }

    #[test]
    fn the_most_is_named_first_and_a_single_one_by_its_name()
    {
        let brought = session(vec![done("Missions", "Gray Imports"), done("Oysters", "One"), done("Oysters", "Two")], Some(0.534));
        assert_eq!(brought_in_words(&brought), "2 Oysters, Gray Imports");
        assert_eq!(gained_in_figures(&brought).as_deref(), Some("+3"));
        assert_eq!(points_in_figures(&brought).as_deref(), Some("+0.53%"));
    }

    #[test]
    fn a_time_without_anything_new_says_so()
    {
        let brought = session(Vec::new(), Some(0.0));
        assert_eq!(brought_in_words(&brought), "Nothing new is done");
        assert_eq!((gained_in_figures(&brought), points_in_figures(&brought)), (None, None));
        let first = SessionProgress { before: None, ..brought };
        assert_eq!(brought_in_words(&first), "The first save there is");
    }
}
