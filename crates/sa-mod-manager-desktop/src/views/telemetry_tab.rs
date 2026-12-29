//! The Telemetry tab: what the manager did so far, as figures, as a list of
//! what happened last, and by mod.

use eframe::egui;
use super::cards::CARD_GAP;
use super::chips::choice;
use super::completion_tab::session_list::{brought_in_words, gained_in_figures, session_hint};
use super::fact_table::HINT_WIDTH;
use super::hint::{Explained, Hint, hint_below};
use super::hints;
use super::local_datetime;
use super::icons::{Icon, Weight, labeled_button};
use super::moments::{ago, day_named, lasting};
use super::page_columns::{PageColumn, page_columns};
use super::page_parts::{Figure, ListLine, LongList, figure_tiles, list_lines, page_head, thousands, titled_card, told};
use super::search_field::search_field;
use super::super::window::{ManagerWindow, PlayedRun, TelemetryEvent};
use crate::theme::{self, colors};
use crate::workspace::SessionProgress;
use std::collections::BTreeMap;

mod crash_places;
mod mods_table;
pub(super) mod run_chart;

const SEARCH_WIDTH: f32 = 280.0;

/// For a game that was started past the manager, or without its mods.
const WITHOUT_PROFILE: &str = "Without a profile";

/// How many events are shown at the least before somebody asks for all of them, and
/// how high one is. A high window shows as many as it has room for.
const FIRST_EVENTS: usize = 10;
const EVENT_HEIGHT: f32 = 46.0;

/// The room above the name of a day, but not of the first one.
const DAY_ROOM: f32 = 6.0;

/// What stands above the lists, and the head and the end of a list.
const ABOVE_THE_LISTS: f32 = 650.0;

/// How many lines of `height` fit below what stands above, but not fewer than `least`.
fn lines_in_view(ui: &egui::Ui, height: f32, least: usize) -> usize
{
    // cast: allow the lines of a window are a few dozen, and a negative room gives none
    let fitting = ((ui.ctx().screen_rect().height() - ABOVE_THE_LISTS) / height).max(0.0) as usize;
    return fitting.max(least);
}

/// The kinds of events, each with the words of its filter, its icon and what the filter does.
const KINDS: [(&str, &str, Icon, &Hint); 3] = [
    ("run", "Runs", Icon::Play, &hints::telemetry::ONLY_RUNS),
    ("import", "Imports", Icon::Import, &hints::telemetry::ONLY_IMPORTS),
    ("install", "Installs", Icon::Export, &hints::telemetry::ONLY_INSTALLS),
];

fn kind_icon(kind: &str) -> Icon
{
    return KINDS.iter().find(|(own, ..)| return *own == kind).map_or(Icon::Clock, |(_, _, icon, _)| return *icon);
}

/// The day over the events of that day.
fn day_head(ui: &mut egui::Ui, day: &str, is_first: bool)
{
    if !is_first
    {
        ui.add_space(DAY_ROOM);
    }
    ui.label(theme::strong(ui, day, theme::SMALL_SIZE).color(colors(ui).muted)).explained(hints::telemetry::ONE_DAY.named(day));
}

impl ManagerWindow
{
    pub(crate) fn telemetry_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        page_head(ui, &hints::telemetry::TELEMETRY, "When you played, and what the manager did. Nothing of it is sent anywhere", |ui| {
            if labeled_button(ui, Icon::Saves, "Save figures", Weight::Plain).explained(&hints::telemetry::EXPORT_FIGURES).clicked()
            {
                self.export_telemetry();
            }
            if labeled_button(ui, Icon::Saves, "Save report…", Weight::Plain).explained(&hints::telemetry::STATE_REPORT).clicked()
            {
                self.export_state_report();
            }
        });
        // What a run brought is read from the saves of the checklist.
        let root = self.game_root();
        self.completion.follow(ui.ctx(), &self.save_source, &root);
        let brought = self.progress_of_runs();
        let runs = self.every_run();
        self.telemetry_figures(ui, &runs);
        let events = self.events_with(&runs);
        let runs: Vec<PlayedRun> = runs.into_iter().map(|run| return self.with_name_of_profile(run)).collect();
        self::run_chart::run_chart(ui, &hints::telemetry::RUN_CHART, 0.0, &runs, &brought);
        self.crash_places_card(ui);
        ui.horizontal_wrapped(|ui| {
            search_field(ui, &mut self.telemetry_search, SEARCH_WIDTH, &hints::telemetry::TELEMETRY_SEARCH);
            choice(ui, &mut self.filters.telemetry_kind, "all".to_string(), "All", None).explained(&hints::telemetry::EVERYTHING_HAPPENED);
            for (kind, words, _, about) in KINDS
            {
                choice(ui, &mut self.filters.telemetry_kind, kind.to_string(), words, None).explained(about);
            }
        });
        page_columns(ui, self, [
            PageColumn::new(1.0, |window, ui| window.recent_activity(ui, &events, &brought)),
            PageColumn::new(1.0, |window, ui| {
                let room = lines_in_view(ui, mods_table::LINE_STEP, 0);
                window.history_of_mods(ui, room);
            }),
        ]);
    }

    /// The run with the name its profile is shown by.
    pub(super) fn with_name_of_profile(&self, run: PlayedRun) -> PlayedRun
    {
        let profile = if run.profile.is_empty() { WITHOUT_PROFILE.to_string() } else { self.profile_label(&run.profile) };
        return PlayedRun { profile, ..run };
    }

    /// What happened, the last first, with the times that only Steam's record has.
    fn events_with(&self, runs: &[PlayedRun]) -> Vec<TelemetryEvent>
    {
        let own = &self.telemetry.runs;
        let only_there = runs.iter().filter(|run| return !own.iter().any(|own| return own.created_unix == run.created_unix));
        let mut events = self.telemetry.recent_events.clone();
        tell_bad_ends(&mut events, runs);
        events.extend(only_there.map(|run| {
            return TelemetryEvent {
                created_unix: run.created_unix,
                kind: "run".to_string(),
                title: run.profile.clone(),
                detail: "From Steam's record".to_string(),
                outcome: Some(run.told.clone()),
                has_failed: run.has_failed,
            };
        }));
        events.sort_by_key(|event| return std::cmp::Reverse(event.created_unix));
        return events;
    }

    fn telemetry_figures(&self, ui: &mut egui::Ui, runs: &[PlayedRun])
    {
        let [warning, danger] = [colors(ui).warning, colors(ui).danger];
        let told = &self.telemetry;
        let bad_ends = runs.iter().filter(|run| return run.has_failed).count();
        let mut figures = vec![
            Figure::new(&hints::telemetry::TIMES_PLAYED, runs.len()),
            Figure::new(&hints::telemetry::TIME_PLAYED, lasting(self::run_chart::whole_time(&runs))),
            Figure::new(&hints::telemetry::IMPORTED, told.imports),
        ];
        // What did not happen needs no tile.
        let seldom = [
            (&hints::telemetry::ENDED_BADLY, bad_ends, danger),
            (&hints::telemetry::FILES_COPIED, told.copied_files, colors(ui).text),
            (&hints::telemetry::FILES_OVERWRITTEN, told.overwritten_files, colors(ui).text),
            (&hints::telemetry::FILES_HELD_BACK, told.blocked_bootstrap, colors(ui).text),
            (&hints::telemetry::DID_NOT_START, told.failed_launches, danger),
            (&hints::telemetry::INSTALLED_FOR_GOOD, told.install_journals, colors(ui).text),
            (&hints::telemetry::RUNS_TO_CLEAN, told.pending_cleanup, warning),
            (&hints::telemetry::FILES_MISSING, told.missing_sources, warning),
        ];
        figures.extend(seldom.into_iter().filter(|(_, count, _)| return *count > 0).map(|(hint, count, color)| {
            return Figure::new(hint, thousands(count)).colored_if(true, color);
        }));
        figure_tiles(ui, &figures);
    }

    fn recent_activity(&self, ui: &mut egui::Ui, every: &[TelemetryEvent], brought: &BTreeMap<u64, SessionProgress>)
    {
        let events = filtered_telemetry_events(TelemetryEventFilter {
            events: every,
            search: &self.telemetry_search,
            kind_filter: &self.filters.telemetry_kind,
        });
        titled_card(ui, Icon::Clock, &hints::telemetry::RECENT, |ui| {
            if events.is_empty()
            {
                told(ui, if every.is_empty() { "Nothing was run or imported yet." } else { "Nothing matches." });
                return;
            }
            let list = LongList::new(ui, "telemetry_events", [events.len(), lines_in_view(ui, EVENT_HEIGHT, FIRST_EVENTS)]);
            let playing = self.run_in_play();
            let mut day_before = String::new();
            list_lines(ui, |ui| {
                for event in events.iter().take(list.shown(ui))
                {
                    let day = day_named(event.created_unix);
                    if day != day_before
                    {
                        day_head(ui, &day, day_before.is_empty());
                        day_before = day;
                    }
                    let playing = playing.as_ref().filter(|run| return event.kind == "run" && run.created_unix == event.created_unix);
                    let session = brought.get(&event.created_unix).filter(|_| return event.kind == "run");
                    self.event_line(ui, event, (playing, session));
                }
            });
            list.more_button(ui);
        });
    }

    fn event_line(&self, ui: &mut egui::Ui, event: &TelemetryEvent, (playing, session): (Option<&PlayedRun>, Option<&SessionProgress>))
    {
        let (icon, color) = match (playing.is_some(), event.has_failed)
        {
            (true, _) => (Icon::Play, colors(ui).done),
            (false, true) => (Icon::Warning, colors(ui).danger),
            (false, false) => (kind_icon(&event.kind), colors(ui).muted),
        };
        let name = match event.kind.as_str()
        {
            "import" => self.name_of_mod(&event.title),
            _ if event.title.is_empty() => WITHOUT_PROFILE.to_string(),
            _ => self.profile_label(&event.title),
        };
        // How it went is what differs from run to run; the profile is mostly the same.
        let so_far = playing.and_then(|run| return run.lasted).map(|length| return format!("Playing now, {} so far", lasting(length)));
        let outcome = so_far.or_else(|| return event.outcome.clone());
        let (title, told) = match outcome
        {
            Some(outcome) => (outcome, format!("{name}  \u{b7}  {}", event.detail)),
            None => (name, event.detail.clone()),
        };
        let line = ListLine { icon, color, title: &title, told: &told, is_chosen: false };
        let response = line.show(ui, |ui| {
            let exact = local_datetime(event.created_unix);
            ui.label(theme::muted(ui, ago(event.created_unix))).explained(hints::telemetry::EVENT_AGE.about(exact));
            if let Some((session, gained)) = session.and_then(|session| return gained_in_figures(session).map(|gained| return (session, gained)))
            {
                ui.add_space(4.0);
                let figure = theme::strong(ui, gained, theme::SMALL_SIZE).color(colors(ui).done);
                ui.label(figure).explained(hints::telemetry::RUN_BROUGHT.about(brought_in_words(session)));
            }
        });
        response.explained_by(|ui| {
            ui.set_max_width(HINT_WIDTH);
            ui.label(theme::strong(ui, title.as_str(), theme::BODY_SIZE));
            ui.label(theme::muted(ui, told.as_str()));
            ui.label(theme::muted(ui, local_datetime(event.created_unix)));
            if let Some(session) = session
            {
                ui.separator();
                session_hint(ui, session);
            }
            hint_below(ui, &hints::telemetry::EVENT);
        });
    }

    /// The name a mod is shown by. One that is no longer here has only its id.
    fn name_of_mod(&self, id: &str) -> String
    {
        let title = self.mod_display(id).title;
        return if title.is_empty() { id.to_string() } else { title };
    }
}

/// Say of the runs how they ended where that is known only from elsewhere: a crash that
/// Windows wrote down is none in the record of the launch.
fn tell_bad_ends(events: &mut [TelemetryEvent], runs: &[PlayedRun])
{
    for event in events.iter_mut().filter(|event| return event.kind == "run" && !event.has_failed)
    {
        if let Some(run) = runs.iter().find(|run| return run.has_failed && run.created_unix == event.created_unix)
        {
            (event.has_failed, event.outcome) = (true, Some(run.told.clone()));
        }
    }
}

pub(super) struct TelemetryEventFilter<'a>
{
    pub(super) events: &'a [TelemetryEvent],
    pub(super) search: &'a str,
    pub(super) kind_filter: &'a str,
}

pub(super) fn filtered_telemetry_events(filter: TelemetryEventFilter<'_>) -> Vec<TelemetryEvent>
{
    let events = filter.events;
    let search = filter.search;
    let kind_filter = filter.kind_filter;
    let needle = search.trim().to_ascii_lowercase();
    return events
        .iter()
        .filter(|event| kind_filter == "all" || event.kind == kind_filter)
        .filter(|event| {
            needle.is_empty()
                || event.title.to_ascii_lowercase().contains(&needle)
                || event.told().to_ascii_lowercase().contains(&needle)
                || event.kind.to_ascii_lowercase().contains(&needle)
        })
        .cloned()
        .collect();
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn a_crash_that_only_windows_saw_is_told_in_the_list_as_well()
    {
        let event = |created_unix, kind: &str| return TelemetryEvent {
            created_unix,
            kind: kind.to_string(),
            title: "Main".to_string(),
            detail: String::new(),
            outcome: Some("Played 5 min".to_string()),
            has_failed: false,
        };
        let run = |created_unix, has_failed| return PlayedRun {
            created_unix,
            profile: "Main".to_string(),
            lasted: Some(300),
            has_failed,
            told: "Crashed after 5 min".to_string(),
            is_now: false,
        };
        let mut events = [event(10, "run"), event(20, "run"), event(20, "import")];
        tell_bad_ends(&mut events, &[run(10, false), run(20, true)]);
        assert_eq!(events.map(|event| return event.has_failed), [false, true, false]);
        let mut crashed = [event(20, "run")];
        tell_bad_ends(&mut crashed, &[run(20, true)]);
        assert_eq!(crashed.map(|event| return event.outcome), [Some("Crashed after 5 min".to_string())]);
    }
}
