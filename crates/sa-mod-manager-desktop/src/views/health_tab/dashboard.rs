//! The Health tab: what the doctor found, the tools that look closer or clean
//! up, and what is kept and can be brought back.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::cards::CARD_GAP;
use super::super::hint::{Explained, Said};
use super::super::hints;
use super::super::icons::{Icon, icon_button};
use super::super::page_columns::{PageColumn, columns_from};
use super::super::page_parts::{card_group, fact_line, fold_card, left_label, page_head, titled_card, told_line};
use super::super::moments::ago;
use super::explained_whole;
use crate::theme::colors;

/// Two columns of this width still hold a finding and its commands.
const LEAST_COLUMN: f32 = 470.0;

/// The names of the groups of tools stand in a column this wide.
const TOOL_GROUP: f32 = 130.0;

/// Tools with one purpose, on a line of their own.
fn tool_line<'a>(ui: &mut egui::Ui, purpose: impl Into<Said<'a>>, draw: impl FnOnce(&mut egui::Ui))
{
    ui.horizontal(|ui| {
        left_label(ui, purpose, TOOL_GROUP);
        ui.horizontal_wrapped(draw);
    });
}

impl ManagerWindow
{
    /// The Health tab: the same findings as `doctor`, with explicit refresh so no
    /// disk work happens on every frame.
    pub(crate) fn health_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        self.health_head(ui);
        self.verdict_card(ui);
        // Below each other, what is wrong and how the game is set up stand above the rest.
        let page = ui.available_width();
        let is_beside = |ui: &egui::Ui| return ui.available_width() < page - CARD_GAP;
        columns_from(LEAST_COLUMN, ui, self, [
            PageColumn::new(1.15, |window, ui| {
                window.findings_list(ui);
                if is_beside(ui)
                {
                    window.kept_copies(ui);
                }
            }),
            PageColumn::new(1.0, |window, ui| {
                window.setup_facts(ui);
                window.tools(ui);
                if !is_beside(ui)
                {
                    window.kept_copies(ui);
                }
                window.sources_and_progress(ui);
            }),
        ]);
    }

    fn kept_copies(&mut self, ui: &mut egui::Ui)
    {
        card_group(ui, &hints::health::KEPT, |ui| {
            self.loader_files_card(ui);
            fold_card(Icon::Remove, &hints::health::TRASH, "Removed mods, old runs and backups").show(ui, |ui| self.trash_panel(ui));
            fold_card(Icon::Copy, &hints::health::STATE_BACKUPS, "Copies of the manager's own records").show(ui, |ui| self.state_backups_panel(ui));
            self.health_save_sets_panel(ui);
            fold_card(Icon::Clock, &hints::health::RETENTION, "How many stay after an update, and the way to remove the rest").show(ui, |ui| self.update_retention_panel(ui));
        });
    }

    fn tools(&mut self, ui: &mut egui::Ui)
    {
        card_group(ui, &hints::health::TOOLS, |ui| {
            self.health_tools(ui);
            self.bootstrap_components(ui);
        });
    }

    /// Where mods and updates come from, and how far the profile is.
    fn sources_and_progress(&mut self, ui: &mut egui::Ui)
    {
        card_group(ui, &hints::health::SOURCES, |ui| {
            self.health_update_status_panel(ui);
            // The body runs only while the card is open, so the catalog check is not
            // repeated every frame.
            fold_card(Icon::Import, &hints::health::DEPENDENCIES, "What the package and your settings say the game needs").show(ui, |ui| self.dependency_catalog_panel(ui));
            fold_card(Icon::Folder, &hints::health::DEV_LINKS, "Working folders that take part in this profile where they lie").show(ui, |ui| self.dev_links_panel(ui));
            fold_card(Icon::Completion, &hints::health::GATE, "What is still open before you call this profile finished").show(ui, |ui| self.completion_gate_panel(ui));
            self.latest_run(ui);
        });
    }

    fn health_head(&mut self, ui: &mut egui::Ui)
    {
        let categories = self.content_categories();
        let loader_label = categories.loader_folders().label();
        let mut about = "What stands in the way of a good run, and how to mend it".to_string();
        if let Some(report) = &self.doctor
        {
            about = format!("Profile {}, checked {}", self.profile_label(&report.profile), ago(report.generated_unix));
            if let Some(activated) = &report.activated_profile
            {
                about = format!("{about}  ·  {loader_label} profile {activated}");
            }
        }
        let is_running = self.health_check.is_running();
        let title = if is_running { hints::health::CHECKING.named(hints::health::PAGE.name) } else { Said::from(&hints::health::PAGE) };
        page_head(ui, title, &about, |ui| {
            if is_running
            {
                ui.spinner();
            }
            else if icon_button(ui, Icon::Reload, &hints::health::LOOK_AGAIN).clicked()
            {
                self.refresh_doctor();
            }
        });
    }

    /// The commands that look closer or clean up, by what they are for.
    fn health_tools(&mut self, ui: &mut egui::Ui)
    {
        let categories = self.content_categories();
        let loader_label = categories.loader_folders().label();
        let loader_rules = crate::planning::LoaderRules::of_game(&self.game_root());
        titled_card(ui, Icon::Health, &hints::health::LOOK_CLOSER, |ui| {
            tool_line(ui, &hints::health::FOR_GAME_FOLDER, |ui| {
                if ui.button("Check the programs").explained(&hints::health::CHECK_PROGRAMS).clicked()
                {
                    self.refresh_bootstrap();
                }
                if ui.button("Remember it as it is").explained(&hints::health::REMEMBER).clicked()
                {
                    self.create_baseline_now();
                }
                if ui.button("What changed since").explained(&hints::health::CHANGED_SINCE).clicked()
                {
                    self.check_baseline_now();
                }
            });
            if let Some(summary) = &self.summaries.baseline
            {
                told_line(ui, summary).explained(&hints::health::BASELINE_RESULT);
            }
            if let Some(report) = &self.bootstrap_report
            {
                let found = match (report.errors, report.warnings)
                {
                    (0, 0) => "Every program and loader is there.".to_string(),
                    (0, optional) => format!("What the game needs is there; {optional} of the optional loaders are not."),
                    (needed, _) => format!("{needed} of the programs and loaders that the game needs are missing."),
                };
                told_line(ui, &found).explained(&hints::health::PROGRAMS_RESULT);
            }
            tool_line(ui, &hints::health::FOR_CLEANING, |ui| {
                if ui.button("Clear old runs\u{2026}").explained(&hints::health::OLD_RUNS).clicked()
                {
                    self.request_collect_old_runs();
                }
                let unused = format!("Remove unused {loader_label} profiles\u{2026}");
                if let Some(profiles) = loader_rules.profiles()
                    && ui
                        .button(&unused)
                        .explained(hints::health::UNUSED_PROFILES.named(&unused).now(format!("The sections of the manager are called {}", profiles.managed_sections())))
                        .clicked()
                {
                    self.request_prune_folder_loader();
                }
            });
            tool_line(ui, &hints::health::FOR_ONE_FILE, |ui| {
                if ui
                    .button("Inspect save file…")
                    .explained(&hints::health::INSPECT_SAVE)
                    .clicked()
                {
                    self.inspect_save_file_from_ui();
                }
                if ui.button("Inspect archive…").explained(&hints::health::INSPECT_ARCHIVE).clicked()
                {
                    self.inspect_archive_from_ui();
                }
            });
            tool_line(ui, &hints::health::FOR_THIS_PROFILE, |ui| {
                if ui
                    .button("Save a record…")
                    .explained(&hints::health::SAVE_RECORD)
                    .clicked()
                {
                    self.export_experiment_record();
                }
                if ui
                    .button("Compare with a record…")
                    .explained(&hints::health::COMPARE_RECORD)
                    .clicked()
                {
                    self.verify_experiment_record_from_ui();
                }
            });
        });
    }

    /// The parts the last check of the bootstrap looked at.
    fn bootstrap_components(&mut self, ui: &mut egui::Ui)
    {
        let Some(report) = &self.bootstrap_report else
        {
            return;
        };
        let state = format!("{} checked", report.checks.len());
        fold_card(Icon::Game, &hints::health::PROGRAMS, &state).show(ui, |ui| {
            let colors = colors(ui);
            for check in &report.checks
            {
                let color = match (check.ok, check.required)
                {
                    (true, _) => colors.done,
                    (false, true) => colors.danger,
                    (false, false) => colors.warning,
                };
                explained_whole(ui, hints::health::PROGRAM_PART.named(&check.label).now(&check.detail), |ui| {
                    ui.horizontal(|ui| {
                        (if check.ok { Icon::Check } else { Icon::Warning }).show(ui, 14.0, color);
                        fact_line(ui, &check.label, &check.detail);
                    });
                });
            }
        });
    }

    fn latest_run(&self, ui: &mut egui::Ui)
    {
        let Some(report) = &self.doctor else
        {
            return;
        };
        if report.last_run.is_none() && report.latest_journal.is_none()
        {
            return;
        }
        fold_card(Icon::Text, &hints::health::RUN_RECORDS, "Its number and its journal, for whoever looks closer").show(ui, |ui| {
            if let Some(run) = &report.last_run
            {
                let code = run.exit_code.map(|code| return format!(", exit code {code}")).unwrap_or_default();
                told_line(ui, &format!("Last run: {}{code} ({})", run.result, run.txid)).explained(&hints::health::LAST_RUN);
            }
            if let Some(journal) = &report.latest_journal
            {
                told_line(ui, &format!("Latest journal: {journal}")).explained(&hints::health::LATEST_JOURNAL);
            }
        });
    }
}
