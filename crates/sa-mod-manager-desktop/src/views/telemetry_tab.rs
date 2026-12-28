//! The Telemetry tab: what the manager did so far, as figures, as a list of
//! what happened last, and by mod.

use eframe::egui;
use super::cards::CARD_GAP;
use super::chips::choice;
use super::completion_tab::session_list::{gained_in_figures, session_hint};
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

/// The kinds of events, each with the words of its filter and its icon.
const KINDS: [(&str, &str, Icon); 3] = [("run", "Runs", Icon::Play), ("import", "Imports", Icon::Import), ("install", "Installs", Icon::Export)];

fn kind_icon(kind: &str) -> Icon
{
    return KINDS.iter().find(|(own, _, _)| return *own == kind).map_or(Icon::Clock, |(_, _, icon)| return *icon);
}

/// The day over the events of that day.
fn day_head(ui: &mut egui::Ui, day: &str, is_first: bool)
{
    if !is_first
    {
        ui.add_space(DAY_ROOM);
    }
    ui.label(theme::strong(ui, day, theme::SMALL_SIZE).color(colors(ui).muted));
}

impl ManagerWindow
{
    pub(crate) fn telemetry_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        page_head(ui, "Telemetry", "When you played, and what the manager did. Nothing of it is sent anywhere", |ui| {
            if labeled_button(ui, Icon::Export, "Figures", Weight::Plain).on_hover_text("Write these figures and lists as JSON").clicked()
            {
                self.export_telemetry();
            }
            if labeled_button(ui, Icon::Export, "State report…", Weight::Plain)
                .on_hover_text(
                    "Write `report state` (profile, mods, preflight, conflicts, dependencies, \
                     baseline, trash) as Markdown or JSON",
                )
                .clicked()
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
        self::run_chart::run_chart(ui, "How long you played", 0.0, &runs, &brought);
        self.crash_places_card(ui);
        ui.horizontal_wrapped(|ui| {
            search_field(ui, &mut self.telemetry_search, SEARCH_WIDTH, ["Search the telemetry", "Search"]);
            choice(ui, &mut self.filters.telemetry_kind, "all".to_string(), "All", None);
            for (kind, words, _) in KINDS
            {
                choice(ui, &mut self.filters.telemetry_kind, kind.to_string(), words, None);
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
            Figure::new("Times played", runs.len()),
            Figure::new("Time played", lasting(self::run_chart::whole_time(&runs))),
            Figure::new("Imports", told.imports),
        ];
        // What did not happen needs no tile.
        let seldom = [
            ("Ended badly", bad_ends, danger),
            ("Files copied", told.copied_files, colors(ui).text),
            ("Files overwritten", told.overwritten_files, colors(ui).text),
            ("Files held back", told.blocked_bootstrap, colors(ui).text),
            ("Did not start", told.failed_launches, danger),
            ("Installs", told.install_journals, colors(ui).text),
            ("Runs to clean up", told.pending_cleanup, warning),
            ("Files missing", told.missing_sources, warning),
        ];
        figures.extend(seldom.into_iter().filter(|(_, count, _)| return *count > 0).map(|(name, count, color)| {
            return Figure::new(name, thousands(count)).colored_if(true, color);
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
        titled_card(ui, Icon::Clock, "Recent activity", |ui| {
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
            ui.label(theme::muted(ui, ago(event.created_unix)));
            if let Some(gained) = session.and_then(gained_in_figures)
            {
                ui.add_space(4.0);
                ui.label(theme::strong(ui, gained, theme::SMALL_SIZE).color(colors(ui).done));
            }
        });
        response.on_hover_ui(|ui| {
            ui.label(event.told());
            ui.weak(local_datetime(event.created_unix));
            if let Some(session) = session
            {
                ui.separator();
                session_hint(ui, session);
            }
        });
    }

    /// The name a mod is shown by. One that is no longer here has only its id.
    fn name_of_mod(&self, id: &str) -> String
    {
        let title = self.mod_display(id).title;
        return if title.is_empty() { id.to_string() } else { title };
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
