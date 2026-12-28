//! The Health tab: what the doctor found, the tools that look closer or clean
//! up, and what is kept and can be brought back.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::cards::CARD_GAP;
use super::super::icons::{Icon, icon_button};
use super::super::page_columns::{PageColumn, columns_from};
use super::super::page_parts::{card_group, fact_line, fold_card, left_label, page_head, titled_card, told};
use super::super::moments::ago;
use crate::theme::colors;

/// Two columns of this width still hold a finding and its commands.
const LEAST_COLUMN: f32 = 470.0;

/// The names of the groups of tools stand in a column this wide.
const TOOL_GROUP: f32 = 130.0;

/// Tools with one purpose, on a line of their own.
fn tool_line(ui: &mut egui::Ui, purpose: &str, draw: impl FnOnce(&mut egui::Ui))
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
        card_group(ui, "Kept and can be brought back", |ui| {
            self.loader_files_card(ui);
            fold_card(Icon::Remove, "Trash", "Removed mods, old runs and backups").show(ui, |ui| self.trash_panel(ui));
            fold_card(Icon::Copy, "State backups", "Copies of the manager's own records").show(ui, |ui| self.state_backups_panel(ui));
            self.health_save_sets_panel(ui);
            fold_card(Icon::Clock, "Update retention", "How many earlier versions of a mod are kept").show(ui, |ui| self.update_retention_panel(ui));
        });
    }

    fn tools(&mut self, ui: &mut egui::Ui)
    {
        card_group(ui, "Tools", |ui| {
            self.health_tools(ui);
            self.bootstrap_components(ui);
        });
    }

    /// Where mods and updates come from, and how far the profile is.
    fn sources_and_progress(&mut self, ui: &mut egui::Ui)
    {
        card_group(ui, "Sources and progress", |ui| {
            self.health_update_status_panel(ui);
            // The body runs only while the card is open, so the catalog check is not
            // repeated every frame.
            fold_card(Icon::Import, "Dependencies", "What the package and your settings say the game needs").show(ui, |ui| self.dependency_catalog_panel(ui));
            fold_card(Icon::Folder, "Development links", "Working folders that take part in this profile where they lie").show(ui, |ui| self.dev_links_panel(ui));
            fold_card(Icon::Completion, "Completion gate", "How far this profile is from being called finished").show(ui, |ui| self.completion_gate_panel(ui));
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
        page_head(ui, "Health", &about, |ui| {
            if self.health_check.is_running()
            {
                ui.spinner().on_hover_text("Looking at the game, its mods and its saves");
            }
            else if icon_button(ui, Icon::Reload, "Look again").clicked()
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
        titled_card(ui, Icon::Health, "Look closer", |ui| {
            tool_line(ui, "Game folder", |ui| {
                if ui.button("Check the programs").on_hover_text("Whether the programs and loaders are there that the game needs").clicked()
                {
                    self.refresh_bootstrap();
                }
                if ui.button("Remember it as it is").on_hover_text("Write down how the game folder looks now (`baseline create`)").clicked()
                {
                    self.create_baseline_now();
                }
                if ui.button("What changed since").on_hover_text("Compare the game folder with what was written down").clicked()
                {
                    self.check_baseline_now();
                }
            });
            if let Some(summary) = &self.summaries.baseline
            {
                told(ui, summary);
            }
            if let Some(report) = &self.bootstrap_report
            {
                told(ui, &match (report.errors, report.warnings)
                {
                    (0, 0) => "Every program and loader is there.".to_string(),
                    (0, optional) => format!("What the game needs is there; {optional} of the optional loaders are not."),
                    (needed, _) => format!("{needed} of the programs and loaders that the game needs are missing."),
                });
            }
            tool_line(ui, "Clean up", |ui| {
                if ui.button("Old runs").on_hover_text("Move the records and copies of old runs to the trash, from where they can be brought back").clicked()
                {
                    self.collect_old_runs();
                }
                if let Some(profiles) = loader_rules.profiles()
                    && ui
                        .button(format!("Unused {loader_label} profiles"))
                        .on_hover_text(format!("Take out the {} sections that no profile uses any more", profiles.managed_sections()))
                        .clicked()
                {
                    self.request_prune_folder_loader();
                }
            });
            tool_line(ui, "One file", |ui| {
                if ui
                    .button("Inspect save file…")
                    .on_hover_text("What the game's plugin says about a save: checksum, name and its own facts. Nothing is changed")
                    .clicked()
                {
                    self.inspect_save_file_from_ui();
                }
                if ui.button("Inspect archive…").on_hover_text("Read-only: what an archive of a game holds, and whether it is sound").clicked()
                {
                    self.inspect_archive_from_ui();
                }
            });
            tool_line(ui, "This profile", |ui| {
                if ui
                    .button("Save a record…")
                    .on_hover_text(
                        "Write a portable record of this profile's identity, environment recipe, \
                         bound save revision and mod source hashes, with a digest",
                    )
                    .clicked()
                {
                    self.export_experiment_record();
                }
                if ui
                    .button("Compare with a record…")
                    .on_hover_text("Compare a saved record with the environment currently on disk")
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
        fold_card(Icon::Game, "Programs and loaders", &state).show(ui, |ui| {
            let colors = colors(ui);
            for check in &report.checks
            {
                let color = match (check.ok, check.required)
                {
                    (true, _) => colors.done,
                    (false, true) => colors.danger,
                    (false, false) => colors.warning,
                };
                ui.horizontal(|ui| {
                    (if check.ok { Icon::Check } else { Icon::Warning }).show(ui, 14.0, color);
                    fact_line(ui, &check.label, &check.detail);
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
        fold_card(Icon::Text, "Records of the last run", "Its number and its journal, for whoever looks closer").show(ui, |ui| {
            if let Some(run) = &report.last_run
            {
                let code = run.exit_code.map(|code| return format!(", exit code {code}")).unwrap_or_default();
                told(ui, &format!("Last run: {}{code} ({})", run.result, run.txid));
            }
            if let Some(journal) = &report.latest_journal
            {
                told(ui, &format!("Latest journal: {journal}"));
            }
        });
    }
}
