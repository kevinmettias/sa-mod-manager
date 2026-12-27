//! The Telemetry tab: what the manager did so far, as figures, as a list of
//! what happened last, and by mod.

use eframe::egui;
use super::cards::CARD_GAP;
use super::chips::choice;
use super::local_datetime;
use super::icons::{Icon, Weight, labeled_button};
use super::moments::ago;
use super::page_columns::{PageColumn, page_columns};
use super::page_parts::{Figure, ListLine, LongList, figure_tiles, list_lines, page_head, titled_card, told};
use super::search_field::search_field;
use super::super::window::{ModTelemetry, ManagerWindow, TelemetryEvent};
use crate::theme::{self, colors};

const SEARCH_WIDTH: f32 = 280.0;

/// The gaps between the eight columns of the table of mods, and how wide one is.
const GAPS_BETWEEN: f32 = 7.0;
const LEAST_BETWEEN: f32 = 22.0;
const MOST_BETWEEN: f32 = 110.0;

/// How many lines each list shows before somebody asks for all of them.
const FIRST_EVENTS: usize = 10;
const FIRST_MODS: usize = 15;

/// The kinds of events, each with the words of its filter and its icon.
const KINDS: [(&str, &str, Icon); 3] = [("run", "Runs", Icon::Play), ("import", "Imports", Icon::Import), ("install", "Installs", Icon::Export)];

fn kind_icon(kind: &str) -> Icon
{
    return KINDS.iter().find(|(own, _, _)| return *own == kind).map_or(Icon::Clock, |(_, _, icon)| return *icon);
}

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
        figure_tiles(ui, &[
            Figure::new("Runs", told.run_journals),
            Figure::new("Ended badly", told.bad_ends).colored_if(told.bad_ends > 0, danger),
            Figure::new("Did not start", told.failed_launches).colored_if(told.failed_launches > 0, danger),
            Figure::new("Imports", told.imports),
            Figure::new("Installs", told.install_journals),
            Figure::new("Files copied", told.copied_files),
            Figure::new("Files overwritten", told.overwritten_files),
            Figure::new("Runs to clean up", told.pending_cleanup).colored_if(told.pending_cleanup > 0, warning),
            Figure::new("Files held back", told.blocked_bootstrap),
            Figure::new("Files missing", told.missing_sources).colored_if(told.missing_sources > 0, warning),
        ]);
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
            let list = LongList::new(ui, "telemetry_events", [events.len(), FIRST_EVENTS]);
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
        let title = if event.kind == "import" { self.name_of_mod(&event.title) } else { self.profile_label(&event.title) };
        let line = ListLine { icon, color, title: &title, told: &event.detail, is_chosen: false };
        let response = line.show(ui, |ui| {
            ui.label(theme::muted(ui, ago(event.created_unix)));
        });
        response.on_hover_text(format!("{}, {}\n{}", event.kind, local_datetime(event.created_unix), event.detail));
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
            let list = LongList::new(ui, "telemetry_mods", [rows.len(), FIRST_MODS]);
            let shown = list.shown(ui);
            egui::ScrollArea::horizontal().id_salt("telemetry_mods").show(ui, |ui| {
                // The room that is left goes between the columns, by what they took a frame ago.
                let kept = ui.id().with("telemetry_mods_width");
                let taken: Option<f32> = ui.data(|data| return data.get_temp(kept));
                let spare = taken.map_or(0.0, |taken| return ui.available_width() - taken);
                let between = (spare / GAPS_BETWEEN).clamp(LEAST_BETWEEN, MOST_BETWEEN);
                let grid = egui::Grid::new("telemetry_mod_history").num_columns(8).striped(true).spacing([between, 8.0]).show(ui, |ui| {
                    ui.label(theme::muted(ui, "Mod"));
                    for title in ["Imports", "Runs", "Installs", "Copied", "Overwritten", "Issues"]
                    {
                        figure_cell(ui, theme::muted(ui, title));
                    }
                    ui.label(theme::muted(ui, "Last seen"));
                    ui.end_row();
                    for row in rows.iter().take(shown)
                    {
                        ui.label(self.name_of_mod(&row.id)).on_hover_text(&row.id);
                        let issues = row.missing_sources.saturating_add(row.blocked_bootstrap);
                        for count in [row.imports, row.runs, row.installs, row.copied_files, row.overwritten_files, issues]
                        {
                            // A nothing is quiet, so the figures stand out.
                            let color = if count == 0 { colors(ui).faint } else { colors(ui).text };
                            figure_cell(ui, egui::RichText::new(count.to_string()).color(color));
                        }
                        ui.label(theme::muted(ui, ago(row.last_seen_unix))).on_hover_text(local_datetime(row.last_seen_unix));
                        ui.end_row();
                    }
                });
                let taken = grid.response.rect.width() - between * GAPS_BETWEEN;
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
                || event.detail.to_ascii_lowercase().contains(&needle)
                || event.kind.to_ascii_lowercase().contains(&needle)
        })
        .cloned()
        .collect();
}
