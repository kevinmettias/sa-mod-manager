//! The bottom status bar: task progress, readiness and the latest status line.

use eframe::egui::{self, Color32, RichText};
use crate::prelude::{ContentIndex, RuntimeCapability};
use super::super::state::UiTab;
use super::super::window::{LoaderLadder, ManagerWindow};
use super::super::theme::colors;
use super::hint::{Explained, Said};
use super::hints::window as hints;
use super::icons::Icon;
use super::page_parts::counted;
use super::overview_tab::{WorkflowStatus, enabled_profile_count, readiness_label, run_status};
use super::scan_findings::{issues_of_scripts, warnings_in_words};

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
/// The update progress bar reserves 120 px.
pub(super) const PROGRESS_BAR_WIDTH: f32 = 120.0;

/// Words of the bar that open the page where more of it stands. Tells whether
/// they were clicked.
fn leads_on<'a>(ui: &mut egui::Ui, text: impl Into<String>, color: Color32, said: impl Into<Said<'a>>) -> bool
{
    let link = ui.link(RichText::new(text).color(color)).on_hover_cursor(egui::CursorIcon::PointingHand);
    return link.explained(said).clicked();
}

impl ManagerWindow
{
    fn task_progress(&self, ui: &mut egui::Ui, label: &str)
    {
        ui.add(egui::Spinner::new());
        ui.strong(format!("{label}…")).explained(hints::WORK_DONE_NOW.named(label));
        if let Some(share) = self.task_share()
        {
            ui.add(egui::ProgressBar::new(share).desired_width(PROGRESS_BAR_WIDTH).show_percentage());
        }
        if let Some(slot) = &self.update.progress
            && let Ok(guard) = slot.lock()
            && let Some(progress) = guard.as_ref()
        {
            ui.label(&progress.stage);
            if let Some(total) = progress.total.filter(|total| return *total > 0)
            {
                let fraction = (progress.received as f32 / total as f32).clamp(0.0, 1.0);
                ui.add(egui::ProgressBar::new(fraction).desired_width(PROGRESS_BAR_WIDTH).show_percentage());
            }
            if progress.total_items > 0
            {
                ui.weak(format!("{}/{}", progress.completed, progress.total_items));
            }
        }
        ui.separator();
    }

    /// Whether the game can be played, and how many mods it is played with.
    fn readiness(&mut self, ui: &mut egui::Ui)
    {
        let colors = colors(ui);
        let is_running = self.is_game_running();
        let spot_color = match run_status(self)
        {
            _ if is_running => colors.done,
            _ if self.is_first_check_running() => colors.faint,
            WorkflowStatus::Ready => colors.done,
            WorkflowStatus::Review => colors.warning,
            WorkflowStatus::Waiting => colors.faint,
        };
        if is_running
        {
            Icon::Play.show(ui, 12.0, spot_color);
        }
        else
        {
            let (spot, light) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
            light.explained(hints::READINESS.named(readiness_label(self)));
            ui.painter().circle_filled(spot.center(), 4.0, spot_color);
        }
        let ink = if is_running { colors.done } else { colors.text };
        if leads_on(ui, readiness_label(self), ink, hints::READINESS.named(readiness_label(self)))
        {
            self.tab = UiTab::Home;
        }
        ui.separator();
        let words = match enabled_profile_count(self)
        {
            0 => "No mod is on".to_string(),
            1 => "1 mod on".to_string(),
            on => format!("{on} mods on"),
        };
        if leads_on(ui, &words, colors.text, hints::MODS_ON.named(&words))
        {
            self.tab = UiTab::Mods;
        }
    }

    /// Files that several mods bring, once the files of the mods were read.
    fn shared_files(&mut self, ui: &mut egui::Ui)
    {
        self.refresh_loader_ladder();
        let in_folders = self.content.ladder.as_ref().map_or(0, LoaderLadder::shared_files);
        let Some(shared) = self.content.index.as_ref().map(ContentIndex::conflict_count) else
        {
            return;
        };
        ui.separator();
        let words = match shared
        {
            0 if in_folders > 0 =>
            {
                let loader = self.content_categories().loader_folders().label().to_string();
                let words = counted(in_folders, "shared file", "shared files");
                if leads_on(ui, &words, colors(ui).warning, hints::SHARED_IN_FOLDERS.named(&words).now(format!("In the folders of {loader}")))
                {
                    self.tab = UiTab::Loader;
                }
                return;
            }
            0 =>
            {
                ui.weak("No shared files").explained(&hints::NOTHING_SHARED);
                return;
            }
            1 => "1 shared file".to_string(),
            count => format!("{count} shared files"),
        };
        if leads_on(ui, &words, colors(ui).warning, hints::SHARED_FILES.named(&words))
        {
            self.content.category = None;
            self.content.conflicts_only = true;
            self.tab = UiTab::Content;
        }
    }

    /// What the loader and the scripts reported. Their names come from the
    /// categories that the package declares.
    fn reported(&mut self, ui: &mut egui::Ui)
    {
        let warning = colors(ui).warning;
        let categories = self.content_categories();
        let name_of = |capability: RuntimeCapability, other: &str| {
            return categories.for_capability(capability).map_or_else(|| return other.to_string(), |category| return category.label());
        };
        if let Some(words) = self.loader_log.as_ref().filter(|log| return !log.is_clean()).map(warnings_in_words)
        {
            ui.separator();
            let label = name_of(RuntimeCapability::FolderPriorities, "Loader");
            let words = format!("{label}: {words}");
            if leads_on(ui, &words, warning, hints::LOADER_REPORTS.named(&words))
            {
                self.tab = UiTab::Loader;
            }
        }
        let issues = self.script_diagnostics.as_ref().map_or(0, issues_of_scripts);
        if issues > 0
        {
            ui.separator();
            let label = name_of(RuntimeCapability::ScriptInventory, "Scripts");
            let words = format!("{label}: {issues} to look at");
            if leads_on(ui, &words, warning, hints::SCRIPT_REPORTS.named(&words))
            {
                self.show_script_issues();
            }
        }
    }

    pub(crate) fn status_bar(&mut self, ui: &mut egui::Ui)
    {
        let busy_label = self.task_label().map(str::to_string);
        ui.horizontal(|ui| {
            if let Some(label) = busy_label
            {
                self.task_progress(ui, &label);
            }
            self.readiness(ui);
            let colors = colors(ui);
            self.shared_files(ui);
            let pending = self.pending_runs.len();
            if pending > 0
            {
                ui.separator();
                Icon::Warning.show(ui, 14.0, colors.warning);
                let words = format!("{pending} to clean");
                if leads_on(ui, &words, colors.warning, hints::TO_CLEAN.named(&words))
                {
                    self.tab = UiTab::Run;
                }
            }
            self.reported(ui);

            // "Ready" stands at the start of the line already.
            if self.status != "ready"
            {
                ui.separator();
                // Last and cut short, so that a long one takes no room from the rest.
                ui.add(egui::Label::new(egui::RichText::new(&self.status).color(colors.muted)).truncate()).explained(hints::LAST_MESSAGE.now(&self.status));
            }
        });
    }
}
