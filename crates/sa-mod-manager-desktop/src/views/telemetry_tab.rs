//! The Telemetry tab: what the manager did so far, as figures, as a list of
//! what happened last, and by mod.

use eframe::egui;
use super::cards::CARD_GAP;
use super::chips::choice;
use super::local_datetime;
use super::icons::{Icon, Weight, labeled_button};
use super::moments::ago;
use super::page_columns::{PageColumn, page_columns};
use super::page_parts::{Figure, ListLine, LongList, figure_tiles, list_lines, page_head, thousands, titled_card, told};
use super::search_field::search_field;
use super::super::window::{ModTelemetry, ManagerWindow, TelemetryEvent};
use crate::theme::{self, colors};

pub(super) mod run_chart;

const SEARCH_WIDTH: f32 = 280.0;

/// How wide the gap between two columns of the table of mods is.
const LEAST_BETWEEN: f32 = 16.0;
const MOST_BETWEEN: f32 = 110.0;

/// How many lines each list shows at the least before somebody asks for all of
/// them, and how high a line is. A high window shows as many as it has room for.
const FIRST_EVENTS: usize = 10;
const EVENT_HEIGHT: f32 = 46.0;
const FIRST_MODS: usize = 15;
const MOD_HEIGHT: f32 = 34.0;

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

/// A column of figures in the table of mods: its title, and the figure of a mod.
type ModColumn = (&'static str, fn(&ModTelemetry) -> usize);

const MOD_COLUMNS: [ModColumn; 6] = [
    ("Imports", |row| return row.imports),
    ("Runs", |row| return row.runs),
    ("Installs", |row| return row.installs),
    ("Copied", |row| return row.copied_files),
    ("Overwritten", |row| return row.overwritten_files),
    ("Issues", |row| return row.missing_sources.saturating_add(row.blocked_bootstrap)),
];

impl ManagerWindow
{
    pub(crate) fn telemetry_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        page_head(ui, "Telemetry", "What the manager did on this computer. Nothing of it is sent anywhere", |ui| {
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
        self.telemetry_figures(ui);
        self::run_chart::run_chart(ui, "How long you played", 0.0, &self.telemetry.runs);
        ui.horizontal_wrapped(|ui| {
            search_field(ui, &mut self.telemetry_search, SEARCH_WIDTH, ["Search the telemetry", "Search"]);
            choice(ui, &mut self.filters.telemetry_kind, "all".to_string(), "All", None);
            for (kind, words, _) in KINDS
            {
                choice(ui, &mut self.filters.telemetry_kind, kind.to_string(), words, None);
            }
        });
        page_columns(ui, self, [
            PageColumn::new(1.0, |window, ui| window.recent_activity(ui)),
            PageColumn::new(1.0, |window, ui| window.history_of_mods(ui)),
        ]);
    }

    fn telemetry_figures(&self, ui: &mut egui::Ui)
    {
        let [warning, danger] = [colors(ui).warning, colors(ui).danger];
        let told = &self.telemetry;
        let mut figures = vec![
            Figure::new("Runs", told.run_journals),
            Figure::new("Ended badly", told.bad_ends).colored_if(told.bad_ends > 0, danger),
            Figure::new("Imports", told.imports),
            Figure::new("Files copied", thousands(told.copied_files)),
            Figure::new("Files overwritten", thousands(told.overwritten_files)),
            Figure::new("Files held back", thousands(told.blocked_bootstrap)),
        ];
        // What did not happen needs no tile.
        let seldom = [
            ("Did not start", told.failed_launches, danger),
            ("Installs", told.install_journals, colors(ui).text),
            ("Runs to clean up", told.pending_cleanup, warning),
            ("Files missing", told.missing_sources, warning),
        ];
        figures.extend(seldom.into_iter().filter(|(_, count, _)| return *count > 0).map(|(name, count, color)| {
            return Figure::new(name, count).colored_if(true, color);
        }));
        figure_tiles(ui, &figures);
    }

    fn recent_activity(&self, ui: &mut egui::Ui)
    {
        let events = filtered_telemetry_events(TelemetryEventFilter {
            events: &self.telemetry.recent_events,
            search: &self.telemetry_search,
            kind_filter: &self.filters.telemetry_kind,
        });
        titled_card(ui, Icon::Clock, "Recent activity", |ui| {
            if events.is_empty()
            {
                told(ui, if self.telemetry.recent_events.is_empty() { "Nothing was run or imported yet." } else { "Nothing matches." });
                return;
            }
            let list = LongList::new(ui, "telemetry_events", [events.len(), lines_in_view(ui, EVENT_HEIGHT, FIRST_EVENTS)]);
            list_lines(ui, |ui| {
                for event in events.iter().take(list.shown(ui))
                {
                    self.event_line(ui, event);
                }
            });
            list.more_button(ui);
        });
    }

    fn event_line(&self, ui: &mut egui::Ui, event: &TelemetryEvent)
    {
        let (icon, color) = if event.has_failed { (Icon::Warning, colors(ui).danger) } else { (kind_icon(&event.kind), colors(ui).muted) };
        let name = if event.kind == "import" { self.name_of_mod(&event.title) } else { self.profile_label(&event.title) };
        // How it went is what differs from run to run; the profile is mostly the same.
        let (title, told) = match &event.outcome
        {
            Some(outcome) => (outcome.clone(), format!("{name}  \u{b7}  {}", event.detail)),
            None => (name, event.detail.clone()),
        };
        let line = ListLine { icon, color, title: &title, told: &told, is_chosen: false };
        let response = line.show(ui, |ui| {
            ui.label(theme::muted(ui, ago(event.created_unix)));
        });
        response.on_hover_text(format!("{}, {}\n{}", event.kind, local_datetime(event.created_unix), event.told()));
    }

    /// The name a mod is shown by. One that is no longer here has only its id.
    fn name_of_mod(&self, id: &str) -> String
    {
        let title = self.mod_display(id).title;
        return if title.is_empty() { id.to_string() } else { title };
    }

    fn history_of_mods(&self, ui: &mut egui::Ui)
    {
        let needle = self.telemetry_search.trim().to_lowercase();
        let is_found = |row: &&ModTelemetry| {
            return needle.is_empty() || row.id.to_lowercase().contains(&needle) || self.name_of_mod(&row.id).to_lowercase().contains(&needle);
        };
        let rows: Vec<&ModTelemetry> = self.telemetry.mod_history.iter().filter(is_found).collect();
        titled_card(ui, Icon::Content, "By mod", |ui| {
            if rows.is_empty()
            {
                told(ui, if self.telemetry.mod_history.is_empty() { "No mod took part in a run yet." } else { "No mod matches." });
                return;
            }
            let list = LongList::new(ui, "telemetry_mods", [rows.len(), lines_in_view(ui, MOD_HEIGHT, FIRST_MODS)]);
            let shown = list.shown(ui);
            // A column of nothing but zeros tells nothing.
            let columns: Vec<ModColumn> =
                MOD_COLUMNS.into_iter().filter(|(_, figure)| return self.telemetry.mod_history.iter().any(|row| return figure(row) > 0)).collect();
            // cast: allow the columns are a handful
            let gaps = columns.len().saturating_add(1) as f32;
            egui::ScrollArea::horizontal().id_salt("telemetry_mods").show(ui, |ui| {
                // The room that is left goes between the columns, by what they took a frame ago.
                let kept = ui.id().with("telemetry_mods_width");
                let taken: Option<f32> = ui.data(|data| return data.get_temp(kept));
                let spare = taken.map_or(0.0, |taken| return ui.available_width() - taken);
                let between = (spare / gaps).clamp(LEAST_BETWEEN, MOST_BETWEEN);
                // What few columns leave over is an empty one, so that the stripes go to the end.
                let rest = Some(spare - between * gaps).filter(|rest| return *rest > between).unwrap_or_default();
                let grid = egui::Grid::new("telemetry_mod_history").num_columns(columns.len().saturating_add(3)).striped(true).spacing([between, 8.0]).show(ui, |ui| {
                    ui.label(theme::muted(ui, "Mod"));
                    for (title, _) in &columns
                    {
                        figure_cell(ui, theme::muted(ui, *title));
                    }
                    ui.label(theme::muted(ui, "Last seen"));
                    if rest > 0.0
                    {
                        ui.allocate_space(egui::vec2(rest - between, 0.0));
                    }
                    ui.end_row();
                    for row in rows.iter().take(shown)
                    {
                        ui.label(self.name_of_mod(&row.id)).on_hover_text(&row.id);
                        for (_, figure) in &columns
                        {
                            let count = figure(row);
                            // A nothing is quiet, so the figures stand out.
                            let color = if count == 0 { colors(ui).faint } else { colors(ui).text };
                            figure_cell(ui, egui::RichText::new(count.to_string()).color(color));
                        }
                        ui.label(theme::muted(ui, ago(row.last_seen_unix))).on_hover_text(local_datetime(row.last_seen_unix));
                        ui.end_row();
                    }
                });
                let taken = grid.response.rect.width() - between * gaps - rest;
                ui.data_mut(|data| data.insert_temp(kept, taken));
            });
            list.more_button(ui);
        });
    }
}

/// A figure at the right side of its column, so that the ones below it line up.
fn figure_cell(ui: &mut egui::Ui, text: egui::RichText) -> egui::Response
{
    return ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| return ui.label(text)).inner;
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
