use crate::prelude::*;
use crate::ui::actions::{ContentFocus, ModCategoryToggle, ProfileRootTargetEdit, ProfileRootToggle};
use crate::workspace::ProfileRootEnabledState;
use eframe::egui;

use super::san_andreas_mod_ui::{
    LaunchSaveSet, ModDetailsTab, ModStatusFilter, ModTelemetry, PendingRunStatus, ROW_HEIGHT,
    ReadmeProposal, ReadmeProposalState, SanAndreasModUi, TelemetryEvent,
};
use super::state::{ModConfigItem, UiTab};
use super::widgets::{infrastructure_grid, selected_profile_entries, should_add_mod_to_profile};
const UI_TINY_GAP: f32 = 2.0;
const UI_SMALL_GAP: f32 = 4.0;
const PROFILE_COMBO_WIDTH: f32 = 160.0;
const NEW_PROFILE_FIELD_WIDTH: f32 = 110.0;
const RUN_TARGET_COMBO_WIDTH: f32 = 200.0;
const GAME_ROOT_FIELD_WIDTH: f32 = 340.0;
const RUNNING_STATUS_RED: u8 = 120;
const RUNNING_STATUS_GREEN: u8 = 190;
const RUNNING_STATUS_BLUE: u8 = 120;
const ANALYSIS_NOTES_MAX_HEIGHT: f32 = 160.0;
/// How many keyed override lines the Conflicts tab previews for one file.
const MOD_CONFLICT_PREVIEW_PAIRS: usize = 40;
const PATCH_OPERATIONS: [&str; 6] = [
    "set-key",
    "remove-key",
    "replace-line",
    "remove-line",
    "insert-after",
    "append-line",
];
const DETAILS_PANEL_MAX_HEIGHT: f32 = 360.0;
const DETAIL_ROW_GAP: f32 = 8.0;
const COMPACT_FIELD_WIDTH: f32 = 140.0;
const MEDIUM_FIELD_WIDTH: f32 = 160.0;
const WIDE_FIELD_WIDTH: f32 = 260.0;
const TOOL_PATH_FIELD_WIDTH: f32 = 320.0;
const MOD_ROW_DRAG_SPEED: f64 = 0.1;
const MODLOADER_DEFAULT_PRIORITY: i32 = 50;
const MODLOADER_MIN_PRIORITY: i32 = 0;
const MODLOADER_MAX_PRIORITY: i32 = 100;
const MODLOADER_PRIORITY_STEP: f64 = 0.25;
const MODLOADER_GRID_COLUMNS: usize = 3;
const GRID_MIN_COL_WIDTH: f32 = 64.0;
const OVERWRITE_PANEL_MAX_HEIGHT: f32 = 200.0;
const OVERWRITE_VISIBLE_FILE_LIMIT: usize = 2000;
const PENDING_RUN_GRID_MIN_COL_WIDTH: f32 = 88.0;
const TELEMETRY_FILTER_WIDTH: f32 = 240.0;
const TELEMETRY_GRID_MIN_COL_WIDTH: f32 = 48.0;
const TELEMETRY_VISIBLE_EVENT_LIMIT: usize = 50;
const TELEMETRY_TITLE_CLIP: usize = 40;
const TELEMETRY_DETAIL_CLIP: usize = 72;
const MAX_LOG_PREVIEW_BYTES: usize = 5000;
const MOD_CONFIG_PANEL_WIDTH: f32 = 440.0;
const MOD_CONFIG_PANEL_HEIGHT: f32 = 560.0;
const ERROR_BANNER_RED: u8 = 200;
const ERROR_BANNER_GREEN: u8 = 64;
const ERROR_BANNER_BLUE: u8 = 64;
const CONFIRM_MODAL_MAX_WIDTH: f32 = 360.0;
const SUMMARY_TILE_MIN_WIDTH: f32 = 136.0;
const WORKFLOW_GRID_MIN_COL_WIDTH: f32 = 120.0;
const LAUNCH_ARGS_FIELD_WIDTH: f32 = 360.0;
const COMPARE_COMBO_WIDTH: f32 = 180.0;
const COMPARE_REPORT_HEIGHT: f32 = 360.0;
const MOD_ROW_NAME_RESERVED_WIDTH: f32 = 205.0;
const MOD_ROW_NAME_MIN_WIDTH: f32 = 140.0;
const MOD_THUMBNAIL_W: f32 = 38.0;
const MOD_THUMBNAIL_IMAGE: f32 = 28.0;
const MODLOADER_BADGE_RED: u8 = 90;
const MODLOADER_BADGE_GREEN: u8 = 150;
const MODLOADER_BADGE_BLUE: u8 = 220;
const ASI_BADGE_RED: u8 = 220;
const ASI_BADGE_GREEN: u8 = 140;
const ASI_BADGE_BLUE: u8 = 60;
const ROOT_OVERRIDE_TARGET_WIDTH: f32 = 180.0;
const CARD_VERTICAL_GAP: f32 = 6.0;
const DROP_TARGET_STROKE_WIDTH: f32 = 2.0;
const SEPARATOR_EDIT_WIDTH: f32 = 220.0;
const CONTENT_GRID_COLUMNS: usize = 4;
const CONTENT_GRID_MIN_COL_WIDTH: f32 = 90.0;
const DEFAULT_OPEN_GROUP_LIMIT: usize = 8;
const LOG_PREVIEW_GRID_MIN_COL_WIDTH: f32 = 60.0;
const MOD_COLOR_SWATCH_WIDTH: f32 = 22.0;
const MOD_COLOR_SWATCH_HEIGHT: f32 = 18.0;
const IMPORT_PATH_FIELD_WIDTH: f32 = 470.0;
const PERCENT_SCALE: f32 = 100.0;
const CATEGORY_INPUT_WIDTH: f32 = 160.0;
const NOTE_EDITOR_ROWS: usize = 4;
const README_EVIDENCE_CLIP: usize = 100;
impl SanAndreasModUi
{
    /// The top toolbar: profile + run target on the first row (the things you
    /// reach for constantly), game folder + maintenance on the second.
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(UI_TINY_GAP);
        ui.horizontal_wrapped(|ui| {
            ui.strong("SA Mod Manager");
            ui.separator();

            ui.label("Profile");
            let mut changed_profile = false;
            let selected_label = self.profile_label(&self.selected_profile);
            let choices: Vec<(String, String, Option<String>)> = self
                .state
                .profiles
                .iter()
                .map(|profile| {
                    (
                        profile.clone(),
                        self.profile_choice_label(profile),
                        self.profile_description(profile).map(str::to_string),
                    )
                })
                .collect();
            egui::ComboBox::from_id_salt("toolbar_profile")
                .selected_text(selected_label)
                .width(PROFILE_COMBO_WIDTH)
                .show_ui(ui, |ui| {
                    for (profile, label, description) in choices
                    {
                        let response =
                            ui.selectable_value(&mut self.selected_profile, profile, label);
                        if response.changed()
                        {
                            changed_profile = true;
                        }
                        if let Some(description) = description
                        {
                            response.on_hover_text(description);
                        }
                    }
                });
            if changed_profile
            {
                self.refresh();
            }
            if ui
                .button("Reload")
                .on_hover_text("Reload the profile list and the selected profile from disk")
                .clicked()
            {
                self.refresh();
            }
            ui.add_sized(
                [NEW_PROFILE_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.profiles.new).hint_text("new profile"),
            );
            if ui.button("New").clicked()
            {
                self.create_profile();
            }

            ui.separator();

            // Run target (MO2's run dropdown), always at hand in the toolbar.
            let selected_label = if self.selected_run_target == 0 {
                "▶ Play current profile".to_string()
            } else {
                self.executables
                    .get(self.selected_run_target - 1)
                    .map(|tool| tool.name.clone())
                    .unwrap_or_else(|| "▶ Play current profile".to_string())
            };
            let tool_names: Vec<String> = self
                .executables
                .iter()
                .map(|tool| tool.name.clone())
                .collect();
            egui::ComboBox::from_id_salt("toolbar_run_target")
                .selected_text(selected_label)
                .width(RUN_TARGET_COMBO_WIDTH)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.selected_run_target, 0, "▶ Play current profile");
                    for (index, name) in tool_names.iter().enumerate()
                    {
                        ui.selectable_value(&mut self.selected_run_target, index + 1, name);
                    }
                });
            let idle = !self.is_busy();
            let plays_through_steam =
                self.selected_run_target == 0 && self.steam_handoff.is_some();
            let (run_label, run_hover) = if plays_through_steam {
                (
                    "Play through Steam ▶",
                    "Make this profile active, close the manager, and let Steam launch it",
                )
            } else if self.selected_run_target == 0 {
                ("Run ▶", "Launch the selected run target")
            } else {
                ("Run tool ▶", "Launch the selected run target")
            };
            if ui
                .add_enabled(idle, egui::Button::new(run_label))
                .on_hover_text(run_hover)
                .on_disabled_hover_text("A background task is running")
                .clicked()
            {
                self.run_selected_target(ui.ctx());
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Game");
            ui.add_sized(
                [GAME_ROOT_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.game_root),
            );
            if ui
                .button("Browse…")
                .on_hover_text("Pick the GTA San Andreas folder")
                .clicked()
            {
                self.browse_game_folder();
            }
            if ui
                .button("Reload")
                .on_hover_text("Re-read manager state from disk (Ctrl+R)")
                .clicked()
            {
                self.refresh();
            }
            if ui
                .button("Initialize")
                .on_hover_text("Create the .sa-mod-manager state folders in the game directory")
                .clicked()
            {
                self.initialize_state();
            }
            let theme_label = if self.dark_mode { "Light" } else { "Dark" };
            if ui
                .button(theme_label)
                .on_hover_text("Switch between light and dark appearance")
                .clicked()
            {
                self.dark_mode = !self.dark_mode;
            }
            if let Some(summary) = self.pending_cleanup_summary()
            {
                ui.separator();
                let warn = ui.visuals().warn_fg_color;
                ui.colored_label(warn, summary);
                if ui.button("Clean finished").clicked()
                {
                    self.request_cleanup_finished();
                }
            }
        });
        self.game_selector_row(ui);
    }
}

impl SanAndreasModUi
{
    /// Registered game instances and the launch variant for the current install.
    /// Selecting an instance switches the manager's game folder in one click.
    fn game_selector_row(&mut self, ui: &mut egui::Ui)
    {
        let current_root = self.inputs.game_root.trim().to_string();
        ui.horizontal_wrapped(|ui| {
            ui.label("Instance");
            let selected_label = load_instances()
                .into_iter()
                .find(|instance| instance.root == current_root)
                .map(|instance| instance.display_name)
                .unwrap_or_else(|| "Choose registered install".to_string());
            egui::ComboBox::from_id_salt("game-instance")
                .selected_text(selected_label)
                .show_ui(ui, |ui| {
                    let instances = load_instances();
                    if instances.is_empty()
                    {
                        ui.weak("No registered instances; run `games --register`");
                    }
                    for instance in instances
                    {
                        let selected = instance.root == current_root;
                        let label = format!("{}  ({})", instance.display_name, instance.root);
                        if ui.selectable_label(selected, label).clicked()
                        {
                            self.inputs.game_root = instance.root.clone();
                            self.inputs.variant.clear();
                            self.refresh();
                        }
                    }
                });

            let install = discover_install_at(Path::new(&current_root));
            if let Some(install) = install
            {
                ui.label("Variant");
                let selected_variant = if self.inputs.variant.is_empty()
                {
                    "Install default".to_string()
                }
                else
                {
                    self.inputs.variant.clone()
                };
                egui::ComboBox::from_id_salt("game-variant")
                    .selected_text(selected_variant)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(self.inputs.variant.is_empty(), "Install default")
                            .clicked()
                        {
                            self.inputs.variant.clear();
                        }
                        for variant in &install.variants
                        {
                            let selected = self.inputs.variant == variant.id;
                            let label = format!("{} ({})", variant.display_name, variant.id);
                            if ui.selectable_label(selected, label).clicked()
                            {
                                self.inputs.variant = variant.id.clone();
                            }
                        }
                    });
            }
        });
    }
}

// folder-organization: coherent: the flat module files are the facade over the subsystem folders beside them; the two-level layout is deliberate
/// The update progress bar reserves 120 px.
const PROGRESS_BAR_WIDTH: f32 = 120.0;

/// Conflict pairs the center panel lists before pointing at the CLI for the
/// rest; a 160-file profile can have dozens of distinct pairs.
const CONFLICT_PAIR_ROWS_SHOWN: usize = 20;

/// Whether a provider row already has a recorded choice.
enum ChoiceDecision
{
    Recorded,
    Pending,
}

impl ChoiceDecision
{
    fn is_recorded(self) -> bool
    {
        return matches!(self, ChoiceDecision::Recorded);
    }
}

impl SanAndreasModUi
{

    /// The left filters column (MO2's Categories/filters pane): narrows the mod
    /// list by status, text, category, and conflicts, and hosts the content scan.
    pub(super) fn filters_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(UI_SMALL_GAP);
        ui.strong("Game Setup");
        let install = discover_install_at(&self.game_root());
        match &install
        {
            Some(install) if !install.adapter.has_sa_runtime_mechanics() => {
                game_descriptor_summary(ui, install);
            }
            _ => game_setup_summary(ui, &self.state.infrastructure),
        }
        ui.separator();
        ui.strong("Filters");
        ui.separator();

        ui.label("Status");
        ui.selectable_value(&mut self.filters.mod_status, ModStatusFilter::All, "All");
        ui.selectable_value(
            &mut self.filters.mod_status,
            ModStatusFilter::Enabled,
            "Enabled",
        );
        ui.selectable_value(
            &mut self.filters.mod_status,
            ModStatusFilter::Disabled,
            "Disabled",
        );
        ui.separator();

        ui.label("Search");
        ui.add(
            egui::TextEdit::singleline(&mut self.filters.mod_text)
                .hint_text("name, author, summary or id")
                .desired_width(f32::INFINITY),
        );
        if ui
            .small_button("Refresh names & thumbnails")
            .on_hover_text(
                "Re-read each package's metadata/readme and cache a thumbnail; confirmed \
                 Nexus/GitHub sources are refreshed too",
            )
            .clicked()
        {
            self.refresh_all_display_metadata(ui.ctx());
        }
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Category");
            if ui.small_button("clear").clicked()
            {
                self.filters.mod_category = None;
            }
        });
        if ui
            .selectable_label(self.filters.mod_category.is_none(), "All categories")
            .clicked()
        {
            self.filters.mod_category = None;
        }
        for category in ContentCategory::all()
        {
            let selected = self.filters.mod_category == Some(category);
            if ui.selectable_label(selected, category.label()).clicked()
            {
                self.filters.mod_category = Some(category);
            }
        }
        ui.separator();

        // User-assigned categories (from mod annotations), if any exist.
        let user_categories: std::collections::BTreeSet<String> = self
            .mod_meta
            .values()
            .flat_map(|meta| meta.categories.iter().cloned())
            .collect();
        if !user_categories.is_empty()
        {
            ui.horizontal(|ui| {
                ui.label("My categories");
                if ui.small_button("clear").clicked()
                {
                    self.filters.mod_user_category = None;
                }
            });
            if ui
                .selectable_label(self.filters.mod_user_category.is_none(), "Any")
                .clicked()
            {
                self.filters.mod_user_category = None;
            }
            for category in &user_categories
            {
                let selected = self.filters.mod_user_category.as_deref() == Some(category.as_str());
                if ui.selectable_label(selected, category).clicked()
                {
                    self.filters.mod_user_category = Some(category.clone());
                }
            }
            ui.separator();
        }

        let scanned = self.content.index.is_some();
        ui.add_enabled_ui(scanned, |ui| {
            ui.checkbox(&mut self.filters.mod_conflicts, "Conflicts only")
                .on_hover_text("Mods that overwrite or are overwritten (needs a content scan)");
        });
        if ui
            .button("Analyze content")
            .on_hover_text("Scan enabled mods for content flags and conflicts")
            .clicked()
        {
            self.rescan_content();
        }
        ui.horizontal(|ui| {
            if ui
                .button("Check updates")
                .on_hover_text("Query each mod's confirmed update source and refresh the badges")
                .clicked()
            {
                self.check_updates_now(ui.ctx());
            }
            let updates_ready = self
                .content
                .updates
                .as_ref()
                .map(|badges| !badges.is_empty())
                .unwrap_or(false);
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if ui
                .add_enabled(
                    updates_ready && !self.is_busy(),
                    egui::Button::new("Update all"),
                )
                .on_hover_text("Review a plan for every available update, then apply it")
                .on_disabled_hover_text(
                    "Run Check updates first; a background task is running",
                )
                .clicked()
            {
                self.plan_update_all();
            }
        });
        match &self.content.index
        {
            Some(index) => {
                let conflicts = index.conflict_count();
                if conflicts == 0
                {
                    ui.weak("no conflicts");
                }
                else
                {
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("{conflicts} conflicts"));
                }
            }
            None => {
                ui.weak("not analyzed");
            }
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !scanned && (self.filters.mod_category.is_some() || self.filters.mod_conflicts)
        {
            ui.weak("category/conflict filters need Analyze");
        }

        ui.separator();
        ui.strong("Diagnostics");
        self.diagnostics_summary(ui);
    }
}


impl SanAndreasModUi
{

    /// ModLoader last-run log health and CLEO health, from the last content scan.
    /// Each issue line is clickable and jumps to its viewer in the Content tab.
    fn diagnostics_summary(&mut self, ui: &mut egui::Ui)
    {
        // Snapshot counts first so the borrow on `self.*` is released before a
        // click mutates `self.tab`/`self.content.category`.
        let modloader = self
            .modloader_log
            .as_ref()
            .map(|log| (log.is_clean(), log.errors.len(), log.warnings.len()));
        let cleo = self.cleo_diagnostics.as_ref().map(|diag| {
            (
                diag.is_empty(),
                diag.blacklisted_plugins.len()
                    + diag.fxt_conflicts.len()
                    + diag.script_issues.len(),
            )
        });
        let warn = ui.visuals().warn_fg_color;

        let modloader_jump = match modloader {
            None => {
                ui.weak("ModLoader: run Analyze");
                false
            }
            Some((true, _, _)) => {
                ui.weak("ModLoader: clean last run");
                false
            }
            Some((false, errors, warnings)) => ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!("ModLoader: {errors} err · {warnings} warn"))
                        .color(warn),
                )
                .on_hover_text("Open the ModLoader viewer")
                .clicked(),
        };
        if modloader_jump
        {
            self.content.category = Some(ContentCategory::ModLoader);
            self.tab = UiTab::Content;
        }

        let cleo_jump = match cleo {
            None => {
                ui.weak("CLEO: run Analyze");
                false
            }
            Some((true, _)) => {
                ui.weak("CLEO: healthy");
                false
            }
            Some((false, count)) => ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!(
                        "CLEO: {count} issue{}",
                        if count == 1 { "" } else { "s" }
                    ))
                    .color(warn),
                )
                .on_hover_text("Open the CLEO viewer")
                .clicked(),
        };
        if cleo_jump
        {
            self.content.category = Some(ContentCategory::Cleo);
            self.tab = UiTab::Content;
        }

        // Overwrite (unmanaged game-folder files) — only meaningful after a scan.
        if self.content.index.is_some()
        {
            let unmanaged = self.overwrite_files.len();
            if unmanaged == 0
            {
                ui.weak("Unmanaged: none");
            } else if ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!("Unmanaged: {unmanaged} files")).color(warn),
                )
                .on_hover_text("Game-folder files no enabled mod owns — see the Play tab")
                .clicked()
            {
                self.tab = UiTab::Run;
            }
        }
    }
}


impl SanAndreasModUi
{

    /// The centre pane — the always-visible mod list (load order) with its profile
    /// settings and per-profile root overrides. This is the heart of the window.
    pub(super) fn mods_center_panel(&mut self, ui: &mut egui::Ui)
    {
        let entries = selected_profile_entries(&self.state, &self.selected_profile);
        let enabled = entries.iter().filter(|entry| entry.enabled).count();
        ui.add_space(UI_SMALL_GAP);
        ui.horizontal(|ui| {
            ui.heading(format!("Mods — {}", self.profile_label(&self.selected_profile)));
            ui.label(format!("{enabled}/{} enabled", entries.len()));
        });
        egui::CollapsingHeader::new("Profile settings")
            .id_salt("profile_settings")
            .show(ui, |ui| {
                self.profile_management_panel(ui);
                self.profile_compare_panel(ui);
                self.profile_launch_args_panel(ui);
            });
        ui.separator();
        if entries.is_empty()
        {
            ui.label("No mods in this profile.");
            ui.horizontal(|ui| {
                if ui.button("Import a mod").clicked()
                {
                    self.tab = UiTab::Import;
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .button("+ Separator")
                .on_hover_text("Add a labeled group divider at the top; move it with ▲/▼")
                .clicked()
            {
                self.add_separator(0);
            }
            if ui
                .button("Solve load order")
                .on_hover_text(
                    "Apply ordering rules (catalog priority_above and each mod's priority_above) and write the result to this profile",
                )
                .clicked()
            {
                self.solve_load_order();
            }
        });
        self.conflict_pair_panel(ui);
        let visible = self.compute_visible_mods(&entries);
        self.profile_mod_order_list(ui, &entries, visible.as_ref());
        self.profile_root_overrides_panel(ui, &entries);
    }
}


impl SanAndreasModUi
{

    /// Winner/loser conflict pairs for the profile, with a button per pair that
    /// moves the losing mod after the winning one. Loaded on request (one
    /// content scan), never recomputed per frame.
    fn conflict_pair_panel(&mut self, ui: &mut egui::Ui)
    {
        let mut load = false;
        let mut prefer: Option<(String, String)> = None;
        let mut choose: Option<(String, String)> = None;
        let mut clear_choice: Option<String> = None;
        egui::CollapsingHeader::new("Conflict pairs (load order)")
            .id_salt("conflict_pair_panel")
            .default_open(false)
            .show(ui, |ui| {
                load = ui
                    .button("Show pairs")
                    .on_hover_text(
                        "Winner/loser pairs across shared files; moving the loser after the winner flips which copy lands (`conflicts --diff` shows what actually differs)",
                    )
                    .clicked();
                let Some(report) = self.conflict_report.as_ref() else {
                    return;
                };
                if report.steps.shared > 0
                {
                    ui.weak(format!(
                        "{} shared external-tool target(s): {} decided, {} undecided (steps are decided in the Steps tab)",
                        report.steps.shared, report.steps.decided, report.steps.undecided
                    ));
                }
                if !report.cross_kind.is_empty()
                {
                    ui.weak(format!(
                        "{} file(s) are copied and also written by an external-tool step (the step overwrites the copy; apply one)",
                        report.cross_kind.len()
                    ));
                    for collision in report.cross_kind.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                    {
                        let chosen = collision
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        ui.monospace(format!(
                            "  {} (copied: {}; step: {}){chosen}",
                            collision.target,
                            collision.copies.join(", "),
                            collision.steps.join(", ")
                        ));
                        Self::provider_choice_row(
                            ui,
                            &collision.target,
                            &collision.providers(),
                            &mut choose,
                        );
                        Self::clear_choice_button(
                            ui,
                            &collision.target,
                            if collision.chosen.is_some()
                            {
                                ChoiceDecision::Recorded
                            }
                            else
                            {
                                ChoiceDecision::Pending
                            },
                            &mut clear_choice,
                        );
                    }
                }
                if !report.bootstrap.is_empty()
                {
                    ui.weak(format!(
                        "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy them; install one provider)",
                        report.bootstrap.len()
                    ));
                    for collision in report.bootstrap.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                    {
                        let chosen = collision
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        ui.monospace(format!(
                            "  {} (providers: {}){chosen}",
                            collision.target,
                            collision.providers.join(", ")
                        ));
                        Self::provider_choice_row(
                            ui,
                            &collision.target,
                            &collision.providers,
                            &mut choose,
                        );
                        Self::clear_choice_button(
                            ui,
                            &collision.target,
                            if collision.chosen.is_some()
                            {
                                ChoiceDecision::Recorded
                            }
                            else
                            {
                                ChoiceDecision::Pending
                            },
                            &mut clear_choice,
                        );
                    }
                }
                let pairs = &report.pairs;
                if pairs.is_empty()
                {
                    ui.weak("No conflicting file pairs in this profile.");
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for pair in pairs.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                        {
                            ui.horizontal(|ui| {
                                let clicked = ui
                                    .small_button(format!("Prefer {}", pair.loser))
                                    .on_hover_text(
                                        "Move the losing mod after the winning one so its copies win the pair's shared files",
                                    )
                                    .clicked();
                                if clicked
                                {
                                    prefer = Some((pair.winner.clone(), pair.loser.clone()));
                                }
                                ui.monospace(format!(
                                    "{} lands over {} for {} shared file(s)",
                                    pair.winner, pair.loser, pair.files
                                ));
                            });
                        }
                        if pairs.len() > CONFLICT_PAIR_ROWS_SHOWN
                        {
                            ui.weak(format!(
                                "{} more pair(s); `conflicts --by-mod` lists all",
                                pairs.len() - CONFLICT_PAIR_ROWS_SHOWN
                            ));
                        }
                    });
            });
        if load
        {
            self.load_conflict_pairs();
        }
        if let Some((winner, loser)) = prefer
        {
            self.prefer_conflict_pair(&winner, &loser);
        }
        if let Some((target, provider)) = choose
        {
            self.set_runtime_choice(&target, &provider);
        }
        if let Some(target) = clear_choice
        {
            self.clear_runtime_choice(&target);
        }
    }
}


impl SanAndreasModUi
{

    /// One "Use N" button per provider for a file load order cannot decide;
    /// hovering names the full mod id. Returns the clicked choice.
    fn provider_choice_row(
        ui: &mut egui::Ui,
        target: &str,
        providers: &[String],
        choice: &mut Option<(String, String)>,
    )
    {
        ui.horizontal(|ui| {
            for (index, provider) in providers.iter().enumerate()
            {
                let clicked = ui
                    .small_button(format!("Use {}", index + 1))
                    .on_hover_text(provider)
                    .clicked();
                if clicked
                {
                    *choice = Some((target.to_string(), provider.clone()));
                }
            }
        });
    }
}


impl SanAndreasModUi
{

    /// The "clear" control for a row that already has a recorded decision.
    fn clear_choice_button(
        ui: &mut egui::Ui,
        target: &str,
        decision: ChoiceDecision,
        clear: &mut Option<String>,
    )
    {
        if !decision.is_recorded()
        {
            return;
        }
        let clicked = ui.small_button("clear").clicked();
        if clicked
        {
            *clear = Some(target.to_string());
        }
    }
}


impl SanAndreasModUi
{

    /// The right detail pane: a top tab strip over the secondary views. The mod
    /// list stays put in the centre; only this pane changes with the tab.
    pub(super) fn detail_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.tab == UiTab::Health && self.doctor.is_none()
        {
            self.refresh_doctor();
        }
        if self.tab == UiTab::Health && self.update.status.is_none()
        {
            self.refresh_update_status();
        }
        if self.tab == UiTab::Health && !self.save_panel.sessions_checked
        {
            self.refresh_save_sessions();
        }
        if self.tab == UiTab::Saves && self.save_panel.policy.is_none()
        {
            self.refresh_saves();
        }
        if self.tab == UiTab::Run
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && self
                .environment
                .as_ref()
                .map(|(profile, _)| profile != &self.selected_profile)
                .unwrap_or(true)
        {
            self.refresh_environment();
        }
        ui.add_space(UI_TINY_GAP);
        let adapter = discover_install_at(&self.game_root()).map(|install| install.adapter);
        // ModLoader is San Andreas-only; a persisted tab on another install
        // would render SA diagnostics against a GTA IV/Saints Row folder.
        let sa_runtime = adapter
            .map(|adapter| adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if self.tab == UiTab::ModLoader && !sa_runtime
        {
            self.tab = UiTab::Game;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.tab, UiTab::Content, "Content");
            if sa_runtime
            {
                ui.selectable_value(&mut self.tab, UiTab::ModLoader, "ModLoader");
            }
            ui.selectable_value(&mut self.tab, UiTab::Import, "Import");
            ui.selectable_value(&mut self.tab, UiTab::Run, "Play");
            ui.selectable_value(&mut self.tab, UiTab::Mods, "Library");
            ui.selectable_value(&mut self.tab, UiTab::Telemetry, "Telemetry");
            ui.selectable_value(&mut self.tab, UiTab::Health, "Health");
            ui.selectable_value(&mut self.tab, UiTab::Saves, "Saves");
            ui.selectable_value(&mut self.tab, UiTab::Game, "Game");
            ui.selectable_value(&mut self.tab, UiTab::Home, "Overview");
        });
        ui.separator();
        // Content and Library manage their own scrolling; wrap the rest so they
        // never overflow the pane.
        match self.tab
        {
            UiTab::Content => self.content_panel(ui),
            UiTab::Mods => self.mods_panel(ui),
            other => {
                egui::ScrollArea::vertical()
                    .id_salt("detail_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match other {
                        UiTab::ModLoader => self.modloader_panel(ui),
                        UiTab::Import => self.import_panel(ui),
                        UiTab::Run => self.run_panel(ui),
                        UiTab::Telemetry => self.telemetry_panel(ui),
                        UiTab::Health => self.health_panel(ui),
                        UiTab::Saves => self.saves_panel(ui),
                        UiTab::Game => self.game_panel(ui),
                        // Overview, plus the retired Profiles tab, land here.
                        _ => self.home_panel(ui),
                    });
            }
        }
    }
}


impl SanAndreasModUi
{
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui)
    {
        let busy_label = self.task_label().map(str::to_string);
        ui.horizontal(|ui| {
            if let Some(label) = busy_label
            {
                ui.add(egui::Spinner::new());
                ui.strong(format!("{label}…"));
                if let Some(slot) = &self.update.progress
                    && let Ok(guard) = slot.lock()
                    && let Some(progress) = guard.as_ref()
                {
                    ui.label(&progress.stage);
                    if let Some(total) = progress.total.filter(|total| *total > 0)
                    {
                        let fraction = (progress.received as f32 / total as f32).clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(fraction)
                            .desired_width(PROGRESS_BAR_WIDTH)
                            .show_percentage(),
                        );
                    }
                    if progress.total_items > 0
                    {
                        ui.weak(format!(
                            "{}/{}",
                            progress.completed, progress.total_items
                        ));
                    }
                }
                ui.separator();
            }
            ui.strong(readiness_label(self));
            ui.separator();

            // At-a-glance state chips, so the status bar is more than a log line.
            let enabled = selected_profile_entries(&self.state, &self.selected_profile)
                .iter()
                .filter(|entry| entry.enabled)
                .count();
            ui.label(format!("{enabled} enabled"));

            if self.game_child.is_some()
            {
                ui.separator();
                let running_color = egui::Color32::from_rgb(
                    RUNNING_STATUS_RED,
                    RUNNING_STATUS_GREEN,
                    RUNNING_STATUS_BLUE,
                );
                ui.colored_label(running_color, "? running");
            }
            if let Some(index) = &self.content.index
            {
                ui.separator();
                let conflicts = index.conflict_count();
                if conflicts > 0
                {
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("{conflicts} conflicts"));
                }
                else
                {
                    ui.weak("0 conflicts");
                }
            }
            let pending = self.pending_runs.len();
            if pending > 0
            {
                ui.separator();
                let warn = ui.visuals().warn_fg_color;
                ui.colored_label(warn, format!("⚠ {pending} to clean"));
            }
            // Post-scan reality checks: what ModLoader logged last run and CLEO
            // health. Only shown when there is something to flag.
            if let Some(log) = &self.modloader_log
            {
                if !log.is_clean()
                {
                    ui.separator();
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("ML {} err", log.errors.len()))
                        .on_hover_text(
                            "ModLoader reported errors last run — see the ModLoader viewer",
                        );
                }
            }
            if let Some(diag) = &self.cleo_diagnostics
            {
                let issues = diag.blacklisted_plugins.len()
                    + diag.fxt_conflicts.len()
                    + diag.script_issues.len();
                if issues > 0
                {
                    ui.separator();
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("CLEO {issues}"))
                        .on_hover_text("CLEO health issues — see the CLEO viewer");
                }
            }

            ui.separator();
            // Status message last, truncated so a long line can't push the chips
            // off-screen.
            ui.add(egui::Label::new(&self.status).truncate());
        });
    }

    /// A dismissible banner for the most recent error, so it persists instead of
    /// being overwritten by the next transient status line.
    pub(super) fn error_banner(&mut self, ctx: &egui::Context)
    {
        let Some(message) = self.last_error.to_owned() else {
            return;
        };
        let color =
            egui::Color32::from_rgb(ERROR_BANNER_RED, ERROR_BANNER_GREEN, ERROR_BANNER_BLUE);
        egui::TopBottomPanel::top("error_banner").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Dismiss").clicked()
                {
                    self.last_error = None;
                }
                ui.colored_label(color, "⚠");
                ui.colored_label(color, message);
            });
        });
    }

    /// Modal confirmation for destructive actions. Runs the queued action on
    /// confirm, discards it on cancel.
    pub(super) fn confirm_modal(&mut self, ctx: &egui::Context)
    {
        let Some(confirm) = self.pending_confirm.as_ref() else {
            return;
        };
        let title = confirm.title.clone();
        let message = confirm.message.clone();
        let confirm_label = confirm.confirm_label.clone();

        let mut confirmed = None;
        // A real modal dims and blocks the background, so destructive-action
        // buttons behind it cannot be clicked while the prompt is open.
        let modal = egui::Modal::new(egui::Id::new("confirm_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading(title);
            ui.label(message);
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button(confirm_label).clicked()
                {
                    confirmed = Some(true);
                }
                if ui.button("Cancel").clicked()
                {
                    confirmed = Some(false);
                }
            });
        });
        // Clicking the dimmed backdrop or pressing Escape cancels the action.
        if modal.should_close()
        {
            confirmed = Some(false);
        }

        match confirmed
        {
            Some(true) => {
                if let Some(confirm) = self.pending_confirm.take()
                {
                    self.run_confirmed_action(confirm.action);
                }
            }
            Some(false) => self.pending_confirm = None,
            None => {}
        }
    }

    /// Confirmation for a managed environment launch when the live saves changed
    /// outside the manager. Accepting preserves them as an external revision.
    pub(super) fn managed_launch_modal(&mut self, ctx: &egui::Context)
    {
        let Some(request) = self.launch.pending_managed.as_ref() else {
            return;
        };
        let changes = request.external_changes.clone();
        let save_set = request.save_set.clone();
        let mut decided: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::new("managed_launch_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading("Live saves changed outside the manager");
            ui.label(format!(
                "Save set `{save_set}` last left a different live save state. Continuing \
                 preserves the current live saves as an external revision, then materializes \
                 the set and restores the live state after the game exits."
            ));
            egui::ScrollArea::vertical()
                .max_height(CONFIRM_MODAL_MAX_WIDTH)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for line in &changes
                    {
                        ui.monospace(line);
                    }
                });
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button("Preserve and launch").clicked()
                {
                    decided = Some(true);
                }
                if ui.button("Cancel").clicked()
                {
                    decided = Some(false);
                }
            });
        });
        if modal.should_close()
        {
            decided = Some(false);
        }
        match decided
        {
            Some(true) =>
            {
                if let Some(mut request) = self.launch.pending_managed.take()
                {
                    request.accept_external = true;
                    self.start_managed_launch(ctx, request);
                }
            }
            Some(false) => self.launch.pending_managed = None,
            None => {}
        }
    }

    /// First-use choice for a profile without a save set: inherit the live
    /// saves once or start an empty vault.
    pub(super) fn vault_choice_modal(&mut self, ctx: &egui::Context)
    {
        let Some(choice) = self.pending_vault_choice.as_ref() else {
            return;
        };
        let save_set = choice.save_set.clone();
        let profile = choice.profile.clone();
        let mut decision: Option<bool> = None;
        let mut cancel = false;
        let modal = egui::Modal::new(egui::Id::new("vault_choice_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading("First managed launch");
            ui.label(format!(
                "Profile `{profile}` has no save set. Create `{save_set}` as its default \
                 vault now?"
            ));
            ui.label(
                "Inheriting the live saves keeps your current progress. Starting empty begins \
                 a new progression; an existing snapshot can still be selected by binding \
                 another set in Health → Save sets and sessions.",
            );
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                if ui.button("Inherit live saves").clicked()
                {
                    decision = Some(true);
                }
                if ui.button("Start empty").clicked()
                {
                    decision = Some(false);
                }
                if ui.button("Cancel").clicked()
                {
                    cancel = true;
                }
            });
        });
        if modal.should_close()
        {
            cancel = true;
        }
        if cancel
        {
            self.pending_vault_choice = None;
        }
        else if let Some(inherit) = decision
        {
            self.resolve_vault_choice(
                ctx,
                if inherit
                {
                    crate::ui::actions::VaultStart::InheritLive
                }
                else
                {
                    crate::ui::actions::VaultStart::Empty
                },
            );
        }
    }

    /// Review modal for updates: every planned mod can be included or left out
    /// before any download or import happens. The chosen flags are written back
    /// to the plan file because applying re-reads it.
    pub(super) fn update_plan_modal(&mut self, ctx: &egui::Context)
    {
        let Some(mut plan) = self.update.plan.take() else {
            return;
        };
        let skipped = plan.skipped.clone();
        let title = if self.update.plan_title.trim().is_empty()
        {
            "Update".to_string()
        }
        else
        {
            self.update.plan_title.clone()
        };
        let count = plan.items.iter().filter(|item| item.include).count();
        let mut decided: Option<bool> = None;
        let modal = egui::Modal::new(egui::Id::new("update_plan_modal")).show(ctx, |ui| {
            ui.set_max_width(CONFIRM_MODAL_MAX_WIDTH);
            ui.heading(title);
            ui.label(format!(
                "{count} update(s) selected. Each is downloaded and re-imported under its \
                 existing id; the current version and the profile are captured first, so \
                 the batch can be rolled back."
            ));
            ui.add_space(DETAIL_ROW_GAP);
            egui::ScrollArea::vertical()
                .max_height(CONFIRM_MODAL_MAX_WIDTH)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for item in plan.items.iter_mut()
                    {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut item.include, "");
                            ui.monospace(item.mod_id.as_str());
                            match &item.from_version
                            {
                                Some(from) => {
                                    ui.label(format!("{from} → {}", item.to_version));
                                }
                                None => {
                                    ui.label(format!("→ {}", item.to_version));
                                }
                            }
                            if item.is_dependency
                            {
                                ui.weak("dependency");
                            }
                            if let Some(size) = item.download.size
                            {
                                ui.weak(human_bytes(size));
                            }
                            if let Some(compatibility) = &item.compatibility
                            {
                                ui.weak(compatibility.as_str());
                            }
                            ui.weak(format!("[{}]", item.source_kind));
                            if let Some(url) = item.page_url.clone()
                            {
                                if ui
                                    .small_button("page")
                                    .on_hover_text(url.as_str())
                                    .clicked()
                                {
                                    ui.ctx()
                                        .open_url(egui::OpenUrl::new_tab(url));
                                }
                            }
                        });
                    }
                });
            if !skipped.is_empty()
            {
                egui::CollapsingHeader::new(format!("Skipped ({})", skipped.len()))
                    .id_salt("update_plan_skipped")
                    .default_open(false)
                    .show(ui, |ui| {
                        for line in &skipped
                        {
                            ui.weak(line);
                        }
                    });
            }
            ui.add_space(DETAIL_ROW_GAP);
            ui.horizontal(|ui| {
                let any = plan.items.iter().any(|item| item.include);
                if ui
                    .add_enabled(any, egui::Button::new("Apply updates"))
                    .clicked()
                {
                    decided = Some(true);
                }
                if ui.button("Cancel").clicked()
                {
                    decided = Some(false);
                }
            });
        });
        if modal.should_close()
        {
            decided = Some(false);
        }
        match decided
        {
            Some(true) =>
            {
                match write_update_plan(&self.game_root(), &plan)
                {
                    Ok(_) =>
                    {
                        self.update.plan = Some(plan);
                        self.apply_pending_update_plan(ctx);
                    }
                    Err(err) =>
                    {
                        self.update.plan = Some(plan);
                        self.record_error(err);
                    }
                }
            }
            Some(false) => {}
            None =>
            {
                self.update.plan = Some(plan);
            }
        }
    }
}
/// Two compact fields side by side.
const DOUBLE_WIDTH: f32 = 2.0;

impl SanAndreasModUi
{
    /// Show a hint while files hover and consume any dropped onto the window.
    pub(super) fn handle_file_drops(&mut self, ctx: &egui::Context)
    {
        let hovering = ctx.input(|input| !input.raw.hovered_files.is_empty());
        if hovering
        {
            egui::Area::new(egui::Id::new("drop_hint"))
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .interactable(false)
                .show(ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.heading("Drop a mod package or GTA folder");
                    });
                });
        }
        let dropped = ctx.input(|input| {
            input
                .raw
                .dropped_files
                .iter()
                .find_map(|file| file.path.clone())
        });
        if let Some(path) = dropped
        {
            self.handle_dropped_path(path);
        }
    }

    pub(super) fn home_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Overview");
        ui.label("Your recommended next step and where this profile sits in the workflow.");
        ui.separator();
        // Profile / enabled / cleanup live in the toolbar + status bar now, and
        // the current profile is the always-visible centre list, so Overview is
        // just guidance: next action, workflow stage, and recent signals. Game
        // Setup moved to the left panel so it is visible on every screen.
        self.next_action_panel(ui);
        ui.separator();
        self.workflow_panel(ui);
        ui.separator();
        self.game_descriptor_panel(ui);
        ui.separator();
        self.recent_signal_panel(ui);
    }

    /// Adapter/strategy information for the selected install, rendered from the
    /// same descriptor the CLI uses (no SA-only assumptions on this page).
    fn game_descriptor_panel(&mut self, ui: &mut egui::Ui)
    {
        let Some(install) = discover_install_at(&self.game_root()) else {
            ui.weak("No supported game install detected at the selected folder.");
            return;
        };
        ui.strong("Game");
        ui.label(format!(
            "{} [{}]",
            install.display_name,
            install.adapter.as_str()
        ));
        ui.weak(&install.root);
        for variant in &install.variants
        {
            ui.label(format!("{} ({})", variant.display_name, variant.id));
            ui.weak(format!(
                "placement {} · launch {} · saves {} · bootstrap {}",
                variant.strategies.placement,
                variant.strategies.launch,
                variant.strategies.saves,
                variant.strategies.bootstrap
            ));
            if !variant.episodes.is_empty()
            {
                ui.weak(format!("episodes: {}", variant.episodes.join(", ")));
            }
        }
    }
}

/// A compact descriptor for non-SA installs, whose layout is not the
/// ModLoader/CLEO/ASI set the SA infrastructure list checks.
fn game_descriptor_summary(ui: &mut egui::Ui, install: &GameInstall)
{
    ui.label(&install.display_name);
    for variant in &install.variants
    {
        ui.weak(format!("{} ({})", variant.display_name, variant.id));
        ui.weak(format!(
            "plugins: {} · saves: {}",
            variant.strategies.placement, variant.strategies.saves
        ));
    }
}

struct SummaryTile<'a>
{
    label: &'a str,
    value: &'a str,
}

fn summary_tile(ui: &mut egui::Ui, tile: SummaryTile<'_>)
{
    let label = tile.label;
    let value = tile.value;
    ui.group(|ui| {
        ui.set_min_width(SUMMARY_TILE_MIN_WIDTH);
        ui.label(label);
        ui.strong(value);
    });
}

/// A dense inline stat (`label value`) with a trailing separator, for packing
/// many counts onto one wrapping line instead of a wall of boxed tiles.
fn stat_inline(ui: &mut egui::Ui, label: &str, value: impl std::fmt::Display)
{
    ui.label(label);
    ui.strong(value.to_string());
    ui.separator();
}

/// Shorten `text` to at most `max` characters with an ellipsis, so long free-text
/// cells cannot blow out a grid's width (full text stays available on hover).
fn clip_text(text: &str, max: usize) -> String
{
    return if text.chars().count() > max
    {
        let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
        clipped.push_str("...");
        clipped
    }
    else
    {
        text.to_string()
    };
}

/// A compact install-status list for the left panel: one ✓/✗ line per detected
/// component (executable, ModLoader, CLEO, ASI), hovering shows the full path.
/// Fits the narrow column, unlike the wide `infrastructure_grid`.
fn game_setup_summary(ui: &mut egui::Ui, infrastructure: &[super::state::InfrastructureItem])
{
    if infrastructure.is_empty()
    {
        ui.weak("Set the game folder to detect component_paths.");
        return;
    }
    let present_color = egui::Color32::from_rgb(
        RUNNING_STATUS_RED,
        RUNNING_STATUS_GREEN,
        RUNNING_STATUS_BLUE,
    );
    let missing_color = ui.visuals().warn_fg_color;
    for item in infrastructure
    {
        let (mark, color) = if item.present {
            ("✓", present_color)
        } else {
            ("✗", missing_color)
        };
        ui.horizontal(|ui| {
            ui.colored_label(color, mark);
            ui.label(&item.label);
        })
        .response
        .on_hover_text(item.path.display().to_string());
    }
}

fn recommended_action(ui_state: &SanAndreasModUi) -> RecommendedAction
{
    if has_cleanable_pending_run(ui_state)
    {
        return RecommendedAction {
            detail: "Finished temporary files are still materialized. Clean them before launching another profile.",
            primary_label: "Clean finished runs",
            primary_tab: None,
            secondary: Some(("Review cleanup", UiTab::Run)),
        };
    }
    if !is_game_executable_present(ui_state)
    {
        return RecommendedAction {
            detail: "The game executable was not detected in the configured folder.",
            primary_label: "Review setup",
            primary_tab: Some(UiTab::Home),
            secondary: None,
        };
    }
    if ui_state.state.mods.is_empty()
    {
        return RecommendedAction {
            detail: "Import a package, review its readme hints, then add it to a profile.",
            primary_label: "Import a mod",
            primary_tab: Some(UiTab::Import),
            secondary: None,
        };
    }
    if enabled_profile_count(ui_state) == 0
    {
        return RecommendedAction {
            detail: "The selected profile has no enabled mods yet — tick them in the centre list.",
            primary_label: "Open library",
            primary_tab: Some(UiTab::Mods),
            secondary: None,
        };
    }
    return RecommendedAction {
        detail: "This profile is ready for an ephemeral launch.",
        primary_label: "Play profile",
        primary_tab: Some(UiTab::Run),
        secondary: Some(("View telemetry", UiTab::Telemetry)),
    };
}

impl SanAndreasModUi
{
    fn next_action_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.group(|ui| {
            ui.heading("Recommended Next Step");
            let action = recommended_action(self);
            ui.label(action.detail);
            ui.horizontal(|ui| {
                if ui.button(action.primary_label).clicked()
                {
                    match action.primary_tab
                    {
                        Some(tab) => self.tab = tab,
                        None => self.cleanup_stale_pending_runs(),
                    }
                }
                if let Some((label, tab)) = action.secondary
                {
                    if ui.button(label).clicked()
                    {
                        self.tab = tab;
                    }
                }
            });
        });
    }

    fn workflow_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Workflow");
        // Game setup lives in the always-visible left panel, so it is not repeated
        // here — the workflow starts from importing mods.
        egui::Grid::new("home_workflow")
            .striped(true)
            .min_col_width(WORKFLOW_GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                workflow_row(
                    ui,
                    "1. Import",
                    import_status(self),
                    "Review archive contents and readme-driven install proposals.",
                );
                workflow_row(
                    ui,
                    "2. Profile",
                    profile_status(self),
                    "Enable mods and set load order in the centre list.",
                );
                workflow_row(
                    ui,
                    "3. Play",
                    run_status(self),
                    "Launch temporarily, then clean the game folder back to vanilla.",
                );
            });
    }

    fn recent_signal_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Recent Signals");
        let issues = self.telemetry.missing_sources + self.telemetry.blocked_bootstrap;
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Readme proposals", value: &self.readme_proposals.len().to_string() });
            summary_tile(ui, SummaryTile { label: "Pending cleanup", value: &self.pending_runs.len().to_string() });
            summary_tile(ui, SummaryTile { label: "Overwrites tracked", value: &self.telemetry.overwritten_files.to_string() });
            summary_tile(ui, SummaryTile { label: "Issues tracked", value: &issues.to_string() });
        });
        ui.horizontal(|ui| {
            if ui.button("Review telemetry").clicked()
            {
                self.tab = UiTab::Telemetry;
            }
            if ui.button("Check cleanup").clicked()
            {
                self.tab = UiTab::Run;
            }
        });
    }
}

struct RecommendedAction
{
    detail: &'static str,
    primary_label: &'static str,
    primary_tab: Option<UiTab>,
    secondary: Option<(&'static str, UiTab)>,
}

fn has_cleanable_pending_run(ui_state: &SanAndreasModUi) -> bool
{
    return ui_state
        .pending_runs
        .iter()
        .any(|record| record.status != PendingRunStatus::Running);
}

fn is_game_executable_present(ui_state: &SanAndreasModUi) -> bool
{
    return ui_state.state.infrastructure.iter().any(|item| {
        item.present && (item.label == "Steam executable" || item.label == "Classic executable")
    });
}

#[derive(Clone, Copy)]
enum WorkflowStatus
{
    Ready,
    Review,
    Waiting,
}

impl WorkflowStatus
{
    fn label(self) -> &'static str
    {
        return match self
        {
            WorkflowStatus::Ready => "ready",
            WorkflowStatus::Review => "needs review",
            WorkflowStatus::Waiting => "waiting",
        };
    }
}

fn workflow_row(ui: &mut egui::Ui, stage: &str, status: WorkflowStatus, detail: &str)
{
    ui.strong(stage);
    ui.label(status.label());
    ui.label(detail);
    ui.end_row();
}

fn import_status(ui_state: &SanAndreasModUi) -> WorkflowStatus
{
    return if !ui_state.readme_proposals.is_empty()
    {
        WorkflowStatus::Review
    }
    else if ui_state.state.mods.is_empty()
    {
        WorkflowStatus::Waiting
    }
    else
    {
        WorkflowStatus::Ready
    };
}

fn profile_status(ui_state: &SanAndreasModUi) -> WorkflowStatus
{
    return if enabled_profile_count(ui_state) > 0
    {
        WorkflowStatus::Ready
    }
    else if ui_state.state.mods.is_empty()
    {
        WorkflowStatus::Waiting
    }
    else
    {
        WorkflowStatus::Review
    };
}

fn readiness_label(ui_state: &SanAndreasModUi) -> &'static str
{
    return match run_status(ui_state)
    {
        WorkflowStatus::Ready => "Ready",
        WorkflowStatus::Review => "Needs review",
        WorkflowStatus::Waiting => "Setup incomplete",
    };
}

fn run_status(ui_state: &SanAndreasModUi) -> WorkflowStatus
{
    return if !ui_state.pending_runs.is_empty()
    {
        WorkflowStatus::Review
    }
    else if enabled_profile_count(ui_state) > 0
    {
        WorkflowStatus::Ready
    }
    else
    {
        WorkflowStatus::Waiting
    };
}

fn count_pending_status(ui_state: &SanAndreasModUi, status: PendingRunStatus) -> usize
{
    return ui_state
        .pending_runs
        .iter()
        .filter(|record| record.status == status)
        .count();
}

fn enabled_profile_count(ui_state: &SanAndreasModUi) -> usize
{
    return selected_profile_entries(&ui_state.state, &ui_state.selected_profile)
        .iter()
        .filter(|entry| entry.enabled)
        .count();
}

const COMPARE_PANEL_MIN_PROFILES: usize = 2;
impl SanAndreasModUi
{
    /// Profile lifecycle actions that were previously CLI-only: set-active,
    /// copy, rename, and delete.
    fn profile_management_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("Set active")
                    .on_hover_text("Use this profile by default (like `profile-use`)")
                    .clicked()
                {
                    self.set_active_selected_profile();
                }
                if ui
                    .button("All off (vanilla)")
                    .on_hover_text("Disable every mod so the next run is vanilla")
                    .clicked()
                {
                    self.set_all_selected_profile_mods(ProfileModActivation::Disabled);
                }
                if ui
                    .button("All on")
                    .on_hover_text("Enable every mod in this profile")
                    .clicked()
                {
                    self.set_all_selected_profile_mods(ProfileModActivation::Enabled);
                }
                if ui
                    .button("Delete")
                    .on_hover_text("Delete this profile (asks first)")
                    .clicked()
                {
                    self.request_delete_profile();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Copy to");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.copy),
                );
                if ui.button("Copy").clicked()
                {
                    self.copy_selected_profile();
                }
                ui.label("Rename to");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.rename),
                );
                if ui.button("Rename").clicked()
                {
                    self.rename_selected_profile();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Title");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH * DOUBLE_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.profile_panel.title_edit)
                        .hint_text("shown instead of the profile id"),
                );
                if ui
                    .button("Save title")
                    .on_hover_text(
                        "Show this title in the profile picker and headings; the profile id and \
                         every environment/save-set key stay unchanged",
                    )
                    .clicked()
                {
                    self.save_profile_display();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Description");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH * DOUBLE_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.profile_panel.description_edit)
                        .hint_text("what this profile is for"),
                );
            });
            ui.horizontal(|ui| {
                if ui
                    .button("Export bundle…")
                    .on_hover_text(
                        "Save this profile and its mod configs as a portable JSON bundle \
                         (mod sources stay behind; re-import those packages where you load it)",
                    )
                    .clicked()
                {
                    self.export_profile_bundle_from_ui();
                }
                if ui
                    .button("Import bundle…")
                    .on_hover_text(
                        "Load a profile bundle exported elsewhere; an existing profile of the \
                         same name is not overwritten",
                    )
                    .clicked()
                {
                    self.import_profile_bundle_from_ui();
                }
            });
        });
    }

    /// Pick two profiles and show the same membership/enabled/load-order diff
    /// as `profile-diff`.
    fn profile_compare_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.state.profiles.len() < COMPARE_PANEL_MIN_PROFILES
        {
            return;
        }
        let profiles: Vec<(String, String)> = self
            .state
            .profiles
            .iter()
            .map(|name| (name.clone(), self.profile_label(name)))
            .collect();
        if self.profile_panel.compare_left.is_empty()
        {
            self.profile_panel.compare_left = self.selected_profile.clone();
        }
        if self.profile_panel.compare_right.is_empty()
        {
            self.profile_panel.compare_right = profiles
                .iter()
                .map(|(id, _)| id.clone())
                .find(|id| id != &self.profile_panel.compare_left)
                .unwrap_or_default();
        }
        egui::CollapsingHeader::new("Compare profiles")
            .id_salt("profile_compare")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("profile_diff_left")
                        .width(COMPARE_COMBO_WIDTH)
                        .selected_text(
                            profiles
                                .iter()
                                .find(|(id, _)| id == &self.profile_panel.compare_left)
                                .map(|(_, label)| label.as_str())
                                .unwrap_or("(choose)"),
                        )
                        .show_ui(ui, |ui| {
                            for (id, label) in &profiles
                            {
                                ui.selectable_value(
                                    &mut self.profile_panel.compare_left,
                                    id.clone(),
                                    label,
                                );
                            }
                        });
                    ui.label("vs");
                    egui::ComboBox::from_id_salt("profile_diff_right")
                        .width(COMPARE_COMBO_WIDTH)
                        .selected_text(
                            profiles
                                .iter()
                                .find(|(id, _)| id == &self.profile_panel.compare_right)
                                .map(|(_, label)| label.as_str())
                                .unwrap_or("(choose)"),
                        )
                        .show_ui(ui, |ui| {
                            for (id, label) in &profiles
                            {
                                ui.selectable_value(
                                    &mut self.profile_panel.compare_right,
                                    id.clone(),
                                    label,
                                );
                            }
                        });
                    if ui
                        .button("Compare")
                        .on_hover_text("Mod membership, enabled state and load-order differences")
                        .clicked()
                    {
                        self.compare_selected_profiles();
                    }
                    if self.profile_panel.compare_report.is_some()
                        // condition-operand: allow: each operand is one yes-or-no question about the panel; a predicate would add a call without naming anything
                        && ui.button("Clear").clicked()
                    {
                        self.profile_panel.compare_report = None;
                    }
                });
                if let Some(report) = &self.profile_panel.compare_report
                {
                    egui::ScrollArea::both()
                        .id_salt("profile_diff_report")
                        .max_height(COMPARE_REPORT_HEIGHT)
                        .show(ui, |ui| {
                            ui.label(
                                egui::RichText::new(render_profile_diff(report)).monospace(),
                            );
                        });
                }
            });
    }

    /// Recompute the compare panel from the two chosen profiles.
    fn compare_selected_profiles(&mut self)
    {
        self.last_error = None;
        let left = self.profile_panel.compare_left.trim().to_string();
        let right = self.profile_panel.compare_right.trim().to_string();
        if left.is_empty() || right.is_empty()
        {
            self.status = "choose two profiles to compare".to_string();
            self.profile_panel.compare_report = None;
            return;
        }
        if left == right
        {
            self.status = "choose two different profiles to compare".to_string();
            self.profile_panel.compare_report = None;
            return;
        }
        match collect_profile_diff(&self.game_root(), &left, &right)
        {
            Ok(report) =>
            {
                self.status = if report.has_differences()
                {
                    format!("compared `{left}` with `{right}`")
                }
                else
                {
                    format!("`{left}` and `{right}` are identical")
                };
                self.profile_panel.compare_report = Some(report);
            }
            Err(error) =>
            {
                self.last_error = Some(error.to_string());
                self.profile_panel.compare_report = None;
            }
        }
    }

    /// Editor for the profile's launch arguments (space-separated), launcher,
    /// and bound variant, mirroring the CLI `profile-args`, `profile-launcher`
    /// and `profile-variant` verbs.
    fn profile_launch_args_panel(&mut self, ui: &mut egui::Ui)
    {
        let saved_args = self
            .state
            .selected_profile
            .as_ref()
            .map(|profile| profile.launch_args.join(" "))
            .unwrap_or_default();
        let saved_launcher = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.launch_executable.clone())
            .unwrap_or_default();
        let saved_variant = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.variant.clone())
            .unwrap_or_default();
        let saved_policy = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("online_policy"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("unspecified")
            .to_string();
        ui.horizontal(|ui| {
            ui.label("Launch args");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.launch_args).hint_text(
                    if saved_args.is_empty()
                    {
                        "-nointro -windowed".to_string()
                    }
                    else
                    {
                        format!("saved: {saved_args}")
                    },
                ),
            );
            if ui
                .button("Save args")
                .on_hover_text("Set this profile's launch arguments")
                .clicked()
            {
                self.save_launch_args();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Launcher");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.launch_executable).hint_text(
                    if saved_launcher.is_empty()
                    {
                        "PlayGTAIV.exe (blank = variant default)".to_string()
                    }
                    else
                    {
                        format!("saved: {saved_launcher}")
                    },
                ),
            );
            if ui
                .button("Save launcher")
                .on_hover_text("Launch this executable under the install root instead of the variant default")
                .clicked()
            {
                self.save_launch_executable();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Variant");
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.profiles.variant).hint_text(
                    if saved_variant.is_empty()
                    {
                        "eflc (blank = install default)".to_string()
                    }
                    else
                    {
                        format!("saved: {saved_variant}")
                    },
                ),
            );
            if ui
                .button("Save variant")
                .on_hover_text(
                    "Bind this profile to a launch variant; an explicit --variant at launch still wins",
                )
                .clicked()
            {
                self.save_profile_variant();
            }
        });
        ui.horizontal(|ui| {
            ui.label("Online policy");
            ui.monospace(&saved_policy);
            if ui
                .button("Single-player")
                .on_hover_text(
                    "Managed launches require a verified offline mode; otherwise the launch is refused",
                )
                .clicked()
            {
                self.set_profile_online_policy_from_ui(OnlinePolicy::SinglePlayer);
            }
            if ui.button("Online").clicked()
            {
                self.set_profile_online_policy_from_ui(OnlinePolicy::Online);
            }
            if ui.button("Clear").clicked()
            {
                self.set_profile_online_policy_from_ui(OnlinePolicy::Unspecified);
            }
        });
        if saved_policy == "online"
        {
            let mut acknowledged = is_profile_online_risk_acknowledged(
                &self.game_root(),
                &self.selected_profile,
            );
            if ui
                .checkbox(
                    &mut acknowledged,
                    "Acknowledge online play with this profile's mods",
                )
                .on_hover_text(
                    "Online play with mods can violate the game's terms or fail anti-cheat; \
                     the manager cannot verify a modded profile is clean",
                )
                .changed()
            {
                self.acknowledge_online_risk_from_ui(acknowledged);
            }
        }
    }
}

impl SanAndreasModUi
{
    /// A Mod-Organizer-style ordered mod list: a drag handle for seamless
    /// drag-to-reorder, ▲/▼ nudges, a directly editable priority index, and a
    /// per-mod enable checkbox. All mutations are collected during the immutable
    /// pass over `entries` and applied afterwards, so `self` is never borrowed
    /// mutably while the rows are drawn.
    /// Resolve which mods the filter bar leaves visible. Returns `None` when no
    /// filter is active, which keeps the list fully reorderable; `Some(set)` of
    /// mod ids otherwise. Category/conflict filters consult the last content scan.
    fn compute_visible_mods(
        &self,
        entries: &[ProfileModEntry],
    ) -> Option<std::collections::BTreeSet<String>>
    {
        let text = self.filters.mod_text.trim().to_ascii_lowercase();
        let filtering = !text.is_empty()
            || self.filters.mod_status != ModStatusFilter::All
            || self.filters.mod_category.is_some()
            || self.filters.mod_conflicts
            || self.filters.mod_user_category.is_some();
        if !filtering
        {
            return None;
        }
        let flags = self.content.index.as_ref().map(per_mod_flags);
        let set = entries
            .iter()
            .filter(|entry| {
                let display = self.mod_display(&entry.id);
                let text_ok = text.is_empty()
                    || entry.id.to_ascii_lowercase().contains(&text)
                    || display.title.to_ascii_lowercase().contains(&text)
                    || display
                        .author
                        .as_deref()
                        .is_some_and(|author| author.to_ascii_lowercase().contains(&text))
                    || display
                        .summary
                        .as_deref()
                        .is_some_and(|summary| summary.to_ascii_lowercase().contains(&text));
                let status_ok = match self.filters.mod_status {
                    ModStatusFilter::All => true,
                    ModStatusFilter::Enabled => entry.enabled,
                    ModStatusFilter::Disabled => !entry.enabled,
                };
                let mod_flags = flags.as_ref().and_then(|map| map.get(&entry.id));
                let category_ok = self.filters.mod_category.is_none_or(|category| {
                    mod_flags.is_some_and(|flags| flags.categories.contains(&category))
                });
                let conflict_ok = !self.filters.mod_conflicts
                    || mod_flags.is_some_and(|flags| flags.overwrites_others || flags.overwritten);
                let user_category_ok =
                    self.filters.mod_user_category.as_ref().is_none_or(|wanted| {
                        self.mod_meta.get(&entry.id).is_some_and(|meta| {
                            meta.categories
                                .iter()
                                .any(|category| category.eq_ignore_ascii_case(wanted))
                        })
                    });
                text_ok && status_ok && category_ok && conflict_ok && user_category_ok
            })
            .map(|entry| entry.id.clone())
            .collect();
        return Some(set);
    }

}
const GRIP_W: f32 = 18.0;
const ON_W: f32 = 26.0;
const PRIO_W: f32 = 52.0;
const MOVE_W: f32 = 54.0;
const SUBSYS_W: f32 = 78.0;
const FLAGS_W: f32 = 170.0;
const MAX_CHIPS: usize = 4;

impl SanAndreasModUi
{

    /// Presentation (name, summary, thumbnail) for every mod row, resolved
    /// before the list borrows the content caches immutably.
    fn mod_row_presentations(
        &mut self,
        ctx: &egui::Context,
        entries: &[ProfileModEntry],
    ) -> BTreeMap<String, (EffectiveDisplay, Option<egui::TextureId>, Option<PathBuf>)>
    {
        return entries
            .iter()
            .map(|entry| {
                let display = self.mod_display(&entry.id);
                let path = display.thumbnail_path.clone();
                let texture = path
                    .as_deref()
                    .and_then(|path| self.thumbnails.get_or_load(ctx, path))
                    .map(|texture| texture.id());
                (entry.id.clone(), (display, texture, path))
            })
            .collect();
    }
}

use super::san_andreas_mod_ui::UiUpdateBadge;

/// The per-mod maps and colors a flags cell reads.
struct ModFlagMaps<'a>
{
    entry_id: &'a str,
    overwrite: Option<&'a BTreeMap<String, ModOverwriteState>>,
    flags: Option<&'a BTreeMap<String, ModContentFlags>>,
    compatibility: Option<&'a BTreeMap<String, GameCompatEvaluation>>,
    updates: Option<&'a BTreeMap<String, UiUpdateBadge>>,
    overwrite_color: egui::Color32,
    overwritten_color: egui::Color32,
}

/// Draw the MO2-style content-flag cell for one mod row.
fn render_mod_flags_cell(ui: &mut egui::Ui, maps: ModFlagMaps<'_>)
{
    let entry_id = maps.entry_id;
    let overwrite_map = maps.overwrite;
    let flags_map = maps.flags;
    let game_compat_map = maps.compatibility;
    let updates_map = maps.updates;
    let overwrite_color = maps.overwrite_color;
    let overwritten_color = maps.overwritten_color;
// Content flags (MO2-style): conflict arrows first,
    // then compact category chips (capped). Only present
    // once the profile's content has been analyzed.
    table_cell(ui, FLAGS_W, |ui| {
        let state =
            overwrite_map.and_then(|map| map.get(entry_id));
        if let Some(state) = state
        {
            let extent = if state.full
            {
                "all provided files"
            }
            else if state.partial
            {
                "some files"
            }
            else
            {
                "no conflicts"
            };
            if state.both
            {
                ui.colored_label(overwrite_color, "⇅").on_hover_text(
                    format!(
                        "Overrides {} file(s) and is overridden in {}; {}",
                        state.wins, state.losses, extent
                    ),
                );
            }
            else
            {
                if state.overwrites_others
                {
                    ui.colored_label(overwrite_color, "⬆")
                        .on_hover_text(format!(
                            "Overrides {} file(s) from lower-priority mods",
                            state.wins
                        ));
                }
                if state.overwritten
                {
                    ui.colored_label(overwritten_color, "⬇")
                        .on_hover_text(format!(
                            "{} file(s) overwritten by higher-priority mods ({})",
                            state.losses, extent
                        ));
                }
            }
        }
        if let Some(evaluation) =
            game_compat_map.and_then(|map| map.get(entry_id))
            && evaluation.status
                == GameCompatStatus::ExplicitIncompatible
        {
            ui.colored_label(overwritten_color, "⚠").on_hover_text(
                format!(
                    "Incompatible with the installed game: {}",
                    evaluation.reason
                ),
            );
        }
        if let Some(badge) =
            updates_map.and_then(|map| map.get(entry_id))
        {
            if badge.own
            {
                ui.colored_label(overwrite_color, "↻").on_hover_text(
                    format!(
                        "Update available{}",
                        badge
                            .latest
                            .as_ref()
                            .map(|latest| format!(": {latest}"))
                            .unwrap_or_default()
                    ),
                );
            }
            if !badge.dependencies.is_empty()
            {
                ui.colored_label(overwritten_color, "⇢").on_hover_text(
                    format!(
                        "Dependency update available: {}",
                        badge.dependencies.join(", ")
                    ),
                );
            }
        }
        if let Some(flags) =
            flags_map.as_ref().and_then(|map| map.get(entry_id))
        {
            if state.is_none() && flags.overwrites_others
            {
                ui.colored_label(overwrite_color, "⬆").on_hover_text(
                    "Overwrites files from lower-priority mods",
                );
            }
            if state.is_none() && flags.overwritten
            {
                ui.colored_label(overwritten_color, "⬇").on_hover_text(
                    "Some files are overwritten by higher-priority mods",
                );
            }
            for category in flags.categories.iter().take(MAX_CHIPS)
            {
                ui.small(category.short_label())
                    .on_hover_text(category.label());
            }
            let extra = flags.categories.len().saturating_sub(MAX_CHIPS);
            if extra > 0
            {
                ui.small(format!("+{extra}"));
            }
        }
    });
}

/// The actions a row's buttons requested this frame.
struct ModRowActions
{
    remove: Option<String>,
    details: Option<String>,
    focus: Option<(String, bool)>,
}

/// Draw the Remove button and the overflow menu, returning what was clicked.
fn render_mod_row_actions(ui: &mut egui::Ui, entry_id: &str) -> ModRowActions
{
    let mut actions = ModRowActions { remove: None, details: None, focus: None };
if ui
        .button("Remove")
        .on_hover_text("Remove this mod from the profile (asks first)")
        .clicked()
{
        actions.remove = Some(entry_id.to_string());
}
    ui.menu_button("⋯", |ui| {
        if ui.button("Details…").clicked()
        {
            actions.details = Some(entry_id.to_string());
            ui.close_menu();
        }
        if ui.button("Show files in Content").clicked()
        {
            actions.focus = Some((entry_id.to_string(), false));
            ui.close_menu();
        }
        if ui.button("Show conflicts in Content").clicked()
        {
            actions.focus = Some((entry_id.to_string(), true));
            ui.close_menu();
        }
    })
    .response
    .on_hover_text("Open this mod's details, files, or conflicts");
    return actions;
}
/// The deferred separator effects one rendered slot can request.
struct SeparatorOutcomeSinks<'a>
{
    collapse: &'a mut Option<String>,
    start_edit: &'a mut Option<String>,
    rename: &'a mut Option<(String, String)>,
    remove: &'a mut Option<String>,
    movement: &'a mut Option<(String, usize)>,
}

/// Fold one slot's outcome into the effects applied after the list is drawn.
fn apply_separator_outcome(outcome: SeparatorOutcome, sinks: SeparatorOutcomeSinks<'_>)
{
    if let Some(value) = outcome.collapse
    {
        *sinks.collapse = Some(value);
    }
    if let Some(value) = outcome.start_edit
    {
        *sinks.start_edit = Some(value);
    }
    if let Some(value) = outcome.rename
    {
        *sinks.rename = Some(value);
    }
    if let Some(value) = outcome.remove
    {
        *sinks.remove = Some(value);
    }
    if let Some(value) = outcome.movement
    {
        *sinks.movement = Some(value);
    }
}
impl SanAndreasModUi
{



    pub(super) fn profile_mod_order_list(
        &mut self,
        ui: &mut egui::Ui,
        entries: &[ProfileModEntry],
        visible: Option<&std::collections::BTreeSet<String>>,
    )
    {
        let count = entries.len();
        let order_ids: Vec<String> = entries.iter().map(|entry| entry.id.clone()).collect();
        // Resolve presentation and textures before borrowing the content caches:
        // the thumbnail cache needs `&mut self`, while the caches below are held
        // immutably for the duration of the list.
        let presentations = self.mod_row_presentations(ui.ctx(), entries);
        // Per-mod content flags come from the last content scan (if any). Cheap
        // to derive from the cached index; absent until the user analyzes.
        let flags_map = self.content.index.as_ref().map(per_mod_flags);
        let overwrite_map = self.content.overwrite.as_ref();
        let game_compat_map = self.content.game_compat.as_ref();
        let updates_map = self.content.updates.as_ref();
        let overwrite_color = egui::Color32::from_rgb(
            RUNNING_STATUS_RED,
            RUNNING_STATUS_GREEN,
            RUNNING_STATUS_BLUE,
        );
        let overwritten_color = ui.visuals().warn_fg_color;
        // Subsystem badges (ModLoader / CLEO / ASI) derived from each mod's
        // install-root kinds — always shown, no content scan required.
        let subsystems: std::collections::BTreeMap<String, (bool, bool, bool)> = self
            .state
            .mods
            .iter()
            .map(|item| {
                let mut modloader = false;
                let mut cleo = false;
                let mut asi = false;
                for root in &item.config.install_roots
                {
                    match root.kind.to_ascii_lowercase().as_str()
                    {
                        "modloader" => modloader = true,
                        "cleo" | "cleo_text" | "cleo_plugin" => cleo = true,
                        "asi" | "plugin" => asi = true,
                        _ => {}
                    }
                }
                (item.config.id.clone(), (modloader, cleo, asi))
            })
            .collect();
        // Per-mod color label + note presence, snapshotted so rows read them
        // without holding a borrow on `self.mod_meta`.
        let mod_marks: std::collections::BTreeMap<String, (Option<egui::Color32>, bool)> = self
            .mod_meta
            .iter()
            .map(|(id, meta)| {
                (
                    id.clone(),
                    (
                        meta.color.as_deref().and_then(meta_color),
                        !meta.note.trim().is_empty(),
                    ),
                )
            })
            .collect();
        // A filter hides rows, which would make drag targets and priority indices
        // point at the wrong slots, so ordering is disabled while one is active.
        let reorderable = visible.is_none();
        // Deferred side effects (at most one fires per frame in practice).
        let mut activation: Option<(String, bool)> = None;
        let mut pending_removal: Option<String> = None;
        let mut reorder: Option<Vec<String>> = None;
        // (mod id, conflicts_only) for a "Show in Content" cross-link click.
        let mut focus: Option<(String, bool)> = None;
        // Mod id to open the per-mod info window for.
        let mut details: Option<String> = None;
        // Separators (labeled dividers) render only in the unfiltered, reorderable
        // view — they are organizational and reordering is off while filtering.
        let entries_len = entries.len();
        let separators = if reorderable {
            self.separators.clone()
        } else {
            Vec::new()
        };
        let collapsed = self.collapsed_separators.clone();
        let mut sep_edit = self.separator_edit.clone();
        let hidden = collapsed_hidden_indices(&separators, &collapsed, entries_len);
        // Deferred separator effects.
        let mut sep_remove: Option<String> = None;
        let mut sep_move: Option<(String, usize)> = None;
        let mut sep_collapse: Option<String> = None;
        let mut sep_rename: Option<(String, String)> = None;
        let mut sep_start_edit: Option<String> = None;
        // Fixed column widths so every row lines up as a real table; the name
        // column flexes to fill whatever the centre pane leaves.
        // Reserve for the trailing Remove/⋯ actions, inter-cell spacing, and the
        // scrollbar; underfill (a small gap) rather than overflow the row.
        let name_w = (ui.available_width()
            - GRIP_W
            - ON_W
            - PRIO_W
            - MOVE_W
            - SUBSYS_W
            - FLAGS_W
            - MOD_ROW_NAME_RESERVED_WIDTH)
            .max(MOD_ROW_NAME_MIN_WIDTH);
        profile_table_header(ui, name_w);
        ui.separator();
        if !reorderable
        {
            ui.weak("Reordering is disabled while a filter is active — clear filters to drag or renumber.");
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // Reorder resolved from a completed drag (source → insertion slot).
                let mut drag_from: Option<usize> = None;
                let mut drop_to: Option<usize> = None;
                for (idx, entry) in entries.iter().enumerate()
                {
                    // Any separators anchored to this display slot render above it.
                    for sep in separators.iter().filter(|sep| sep.position == idx)
                    {
                        let outcome = render_separator_slot(
        ui,
        sep,
        SeparatorSlots {
            collapsed: &collapsed,
            sep_edit: &mut sep_edit,
            entries_len,
        },
    );
                        apply_separator_outcome(outcome, SeparatorOutcomeSinks {
                                collapse: &mut sep_collapse,
                                start_edit: &mut sep_start_edit,
                                rename: &mut sep_rename,
                                remove: &mut sep_remove,
                                movement: &mut sep_move,
                            },
                        );
                    }
                    // Skip rows hidden by the active filter, but keep `idx` tied to
                    // the full list so priority ranks stay truthful.
                    if let Some(set) = visible
                    {
                        if !set.contains(&entry.id)
                        {
                            continue;
                        }
                    }
                    // Hidden inside a collapsed separator section.
                    if hidden.contains(&idx)
                    {
                        continue;
                    }
                    // A move requested by this row via a button or the index field.
                    let mut move_to: Option<usize> = None;
                    let Some((display, thumbnail_texture, thumbnail_path)) =
                        presentations.get(&entry.id)
                    else
                    {
                        continue;
                    };
                    let display = display.clone();
                    let thumbnail_texture = *thumbnail_texture;
                    let thumbnail_initial = display
                        .title
                        .chars()
                        .next()
                        .map(|character| character.to_uppercase().to_string())
                        .unwrap_or_else(|| "?".to_string());
                    if let Some(target) = move_to
                    {
                        reorder = Some(move_in_list(&order_ids, idx, target));
                    }
                    // Drag feedback + drop resolution over the whole row rect —
                    // only when ordering is allowed (no filter active).
                    if reorderable
                    {
                        let row = ui
                            .horizontal(|ui| {
                                // Drag handle — the drag source carries this row index.
                                table_cell(ui, GRIP_W, |ui| {
                                    if reorderable
                                    {
                                        ui.dnd_drag_source(
                                            egui::Id::new(("mod_grip", &entry.id)),
                                            idx,
                                            |ui| {
                                                ui.label("⣿").on_hover_text("Drag to reorder");
                                            },
                                        );
                                    }
                                    else
                                    {
                                        ui.weak("⣿");
                                    }
                                });
                                table_cell(ui, ON_W, |ui| {
                                    let mut enabled = entry.enabled;
                                    if ui
                                        .checkbox(&mut enabled, "")
                                        .on_hover_text(
                                            "Enable or disable this mod in the current profile",
                                        )
                                        .changed()
                                    {
                                        activation = Some((entry.id.clone(), enabled));
                                    }
                                });
                                table_cell(ui, PRIO_W, |ui| {
                                    if reorderable
                                    {
                                        // 1-based priority; typing a new number moves it.
                                        let mut position = idx + 1;
                                        if ui
                                            .add(
                                                egui::DragValue::new(&mut position)
                                                    .range(1..=count.max(1))
                                                    .speed(MOD_ROW_DRAG_SPEED),
                                            )
                                            .on_hover_text(
                                                "Priority — type a number to move this mod there",
                                            )
                                            .changed()
                                        {
                                            let target = position.clamp(1, count) - 1;
                                            if target != idx
                                            {
                                                move_to = Some(target);
                                            }
                                        }
                                    }
                                    else
                                    {
                                        // Read-only true load-order rank while filtered.
                                        ui.monospace(format!("{:>3}", idx + 1)).on_hover_text(
                                            "Load-order position — clear filters to change",
                                        );
                                    }
                                });
                                table_cell(ui, MOVE_W, |ui| {
                                    if reorderable
                                    {
                                        if ui
                                            .add_enabled(idx > 0, egui::Button::new("▲").small())
                                            .on_hover_text("Move up (loads earlier)")
                                            .clicked()
                                        {
                                            move_to = Some(idx - 1);
                                        }
                                        if ui
                                            .add_enabled(
                                                idx + 1 < count,
                                                egui::Button::new("▼").small(),
                                            )
                                            .on_hover_text("Move down (loads later, overwrites)")
                                            .clicked()
                                        {
                                            move_to = Some(idx + 1);
                                        }
                                    }
                                });
                                table_cell(ui, MOD_THUMBNAIL_W, |ui| {
                                    if let Some(texture) = thumbnail_texture
                                    {
                                        let size = egui::vec2(MOD_THUMBNAIL_IMAGE, MOD_THUMBNAIL_IMAGE);
                                        let sized = egui::load::SizedTexture::new(texture, size);
                                        ui.add(egui::Image::new(sized))
                                        .on_hover_text(
                                            thumbnail_path
                                                .as_deref()
                                                .map(|path| path.display().to_string())
                                                .unwrap_or_default(),
                                        );
                                    }
                                    else
                                    {
                                        ui.add_sized(
                                            [MOD_THUMBNAIL_IMAGE, MOD_THUMBNAIL_IMAGE],
                                            egui::Label::new(
                                                egui::RichText::new(&thumbnail_initial).strong(),
                                            ),
                                        );
                                    }
                                });
                                // The mod name is itself a drag source (when ordering
                                // is allowed), so the row body — not just the ⣿ handle
                                // — can be grabbed to reorder. Truncated to the column
                                // and greyed when disabled.
                                table_cell(ui, name_w, |ui| {
                                    let marks =
                                        mod_marks.get(&entry.id).copied().unwrap_or((None, false));
                                    let summary = display.summary.clone();
                                    // Double-click opens the Mod Info dialog. When the
                                    // list is reorderable the name is also a drag
                                    // source (click_and_drag), so dragging it still
                                    // reorders — we feed the drag payload manually.
                                    let sense = if reorderable {
                                        egui::Sense::click_and_drag()
                                    } else {
                                        egui::Sense::click()
                                    };
                                    let mut name_response = None;
                                    ui.vertical(|ui| {
                                        ui.horizontal(|ui| {
                                            if let Some(color) = marks.0
                                            {
                                                ui.colored_label(color, "●")
                                                    .on_hover_text("Color label");
                                            }
                                            let text = if entry.enabled {
                                                egui::RichText::new(&display.title).strong()
                                            } else {
                                                egui::RichText::new(&display.title).weak()
                                            };
                                            name_response = Some(
                                                ui.add(egui::Label::new(text).truncate().sense(sense)),
                                            );
                                            if marks.1
                                            {
                                                ui.small("📝")
                                                    .on_hover_text("Has a note (see Details)");
                                            }
                                        });
                                        if let Some(summary) = summary.as_deref()
                                        {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(summary).small().weak(),
                                                )
                                                .truncate(),
                                            );
                                        }
                                    });
                                    if let Some(name) = name_response
                                    {
                                        if reorderable && name.dragged()
                                        {
                                            egui::DragAndDrop::set_payload(ui.ctx(), idx);
                                        }
                                        if name.double_clicked()
                                        {
                                            details = Some(entry.id.clone());
                                        }
                                        let mut hover = format!("{}\nid: {}", display.title, entry.id);
                                        hover.push_str(&format!(
                                            "\njson: {}",
                                            entry.config.display()
                                        ));
                                        if let Some(author) = display.author.as_deref()
                                        {
                                            hover.push_str(&format!("\nauthor: {author}"));
                                        }
                                        if let Some(version) = display.version.as_deref()
                                        {
                                            hover.push_str(&format!("\nversion: {version}"));
                                        }
                                        if let Some(summary) = display.summary.as_deref()
                                        {
                                            hover.push_str(&format!("\n\n{summary}"));
                                        }
                                        name.on_hover_text(hover);
                                    }
                                });
                                // Subsystem badges (always on): which loader systems
                                // this mod installs into.
                                table_cell(ui, SUBSYS_W, |ui| {
                                    if let Some((modloader, cleo, asi)) =
                                        subsystems.get(&entry.id).copied()
                                    {
                                        if modloader
                                        {
                                            let modloader_color = egui::Color32::from_rgb(
                                                MODLOADER_BADGE_RED,
                                                MODLOADER_BADGE_GREEN,
                                                MODLOADER_BADGE_BLUE,
                                            );
                                            ui.colored_label(modloader_color, "M")
                                                .on_hover_text("ModLoader mod");
                                        }
                                        if cleo
                                        {
                                            let cleo_color = egui::Color32::from_rgb(
                                                RUNNING_STATUS_RED,
                                                RUNNING_STATUS_GREEN,
                                                RUNNING_STATUS_BLUE,
                                            );
                                            ui.colored_label(cleo_color, "C")
                                                .on_hover_text("CLEO script");
                                        }
                                        if asi
                                        {
                                            let asi_color = egui::Color32::from_rgb(
                                                ASI_BADGE_RED,
                                                ASI_BADGE_GREEN,
                                                ASI_BADGE_BLUE,
                                            );
                                            ui.colored_label(asi_color, "A")
                                                .on_hover_text("ASI plugin");
                                        }
                                    }
                                });
                                render_mod_flags_cell(
                                    ui,
                                    ModFlagMaps {
                                        entry_id: &entry.id,
                                        overwrite: overwrite_map,
                                        flags: flags_map.as_ref(),
                                        compatibility: game_compat_map,
                                        updates: updates_map,
                                        overwrite_color,
                                        overwritten_color,
                                    },
                                );
                                let actions = render_mod_row_actions(ui, &entry.id);
                                if let Some(id) = actions.remove
                                {
                                    pending_removal = Some(id);
                                }
                                if let Some(id) = actions.details
                                {
                                    details = Some(id);
                                }
                                if let Some(target) = actions.focus
                                {
                                    focus = Some(target);
                                }
                            })
                            .response;
                        let row_zone = ui.interact(
                            row.rect,
                            egui::Id::new(("mod_row", &entry.id)),
                            egui::Sense::hover(),
                        );
                        draw_mod_row_drop_hover(ui, &row, &row_zone);
                        if let Some((from, to)) = mod_row_drop_release(ui, &row, &row_zone, idx)
                        {
                            drag_from = Some(from);
                            drop_to = Some(to);
                        }
                    }
                }
                // Separators positioned at or past the end sit below every mod.
                for sep in separators.iter().filter(|sep| sep.position >= entries_len)
                {
                    let outcome = render_separator_slot(
        ui,
        sep,
        SeparatorSlots {
            collapsed: &collapsed,
            sep_edit: &mut sep_edit,
            entries_len,
        },
    );
                    apply_separator_outcome(outcome, SeparatorOutcomeSinks {
                            collapse: &mut sep_collapse,
                            start_edit: &mut sep_start_edit,
                            rename: &mut sep_rename,
                            remove: &mut sep_remove,
                            movement: &mut sep_move,
                        },
                    );
                }
                if let (Some(from), Some(to)) = (drag_from, drop_to)
                {
                    // A drop onto the source's own slot (or its lower edge) is a no-op.
                    if to != from && to != from + 1
                    {
                        let adjusted = if from < to { to - 1 } else { to };
                        reorder = Some(move_in_list(&order_ids, from, adjusted));
                    }
                }
            });
        let actions = ProfileOrderListActions
        {
            activation,
            reorder,
            pending_removal,
            focus,
            details,
            separator: SeparatorActions {
                edit: sep_edit,
                start_edit: sep_start_edit,
                collapse: sep_collapse,
                rename: sep_rename,
                movement: sep_move,
                remove: sep_remove,
            },
        };
        self.apply_profile_order_list_actions(actions);
    }
}


fn profile_table_header(ui: &mut egui::Ui, name_w: f32)
{
    ui.horizontal(|ui| {
        table_cell(ui, GRIP_W, |_ui| {});
        table_cell(ui, ON_W, |ui| {
            ui.strong("On");
        });
        table_cell(ui, PRIO_W, |ui| {
            ui.strong("#").on_hover_text("Load-order priority");
        });
        table_cell(ui, MOVE_W, |_ui| {});
        table_cell(ui, MOD_THUMBNAIL_W, |_ui| {});
        table_cell(ui, name_w, |ui| {
            ui.strong("Mod");
        });
        table_cell(ui, SUBSYS_W, |ui| {
            ui.strong("Subsys").on_hover_text("ModLoader / CLEO / ASI");
        });
        table_cell(ui, FLAGS_W, |ui| {
            ui.strong("Flags");
        });
        ui.strong("Actions");
    });
}

struct SeparatorOutcome
{
    collapse: Option<String>,
    start_edit: Option<String>,
    rename: Option<(String, String)>,
    remove: Option<String>,
    movement: Option<(String, usize)>,
}

/// The collapse/edit state one separator slot renders against.
struct SeparatorSlots<'a>
{
    collapsed: &'a BTreeSet<String>,
    sep_edit: &'a mut Option<(String, String)>,
    entries_len: usize,
}

fn render_separator_slot(
    ui: &mut egui::Ui,
    sep: &Separator,
    slots: SeparatorSlots<'_>,
) -> SeparatorOutcome
{
    let SeparatorSlots {
        collapsed,
        sep_edit,
        entries_len,
    } = slots;
    let editing = sep_edit.as_ref().is_some_and(|(id, _)| *id == sep.id);
    let mut buf = sep_edit
        .as_ref()
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    let action = separator_header(
        ui,
        sep,
        SeparatorHeaderState {
            collapsed: collapsed.contains(&sep.id),
            editing,
            buf: &mut buf,
        },
    );
    let edit_state = SeparatorEditState::from_editing(editing);
    update_separator_edit_buffer(edit_state, sep_edit.as_mut(), &buf);
    let mut outcome = SeparatorOutcome {
        collapse: None,
        start_edit: None,
        rename: None,
        remove: None,
        movement: None,
    };
    match action
    {
        Some(SeparatorAction::ToggleCollapse) => outcome.collapse = Some(sep.id.clone()),
        Some(SeparatorAction::StartEdit) => outcome.start_edit = Some(sep.id.clone()),
        Some(SeparatorAction::Commit) => outcome.rename = Some((sep.id.clone(), buf)),
        Some(SeparatorAction::Remove) => outcome.remove = Some(sep.id.clone()),
        Some(SeparatorAction::MoveUp) =>
        {
            outcome.movement = Some((sep.id.clone(), sep.position.saturating_sub(1)));
        }
        Some(SeparatorAction::MoveDown) =>
        {
            outcome.movement = Some((sep.id.clone(), (sep.position + 1).min(entries_len)));
        }
        None =>
        {}
    }

    return outcome;
}
struct SeparatorActions
{
    edit: Option<(String, String)>,
    start_edit: Option<String>,
    collapse: Option<String>,
    rename: Option<(String, String)>,
    movement: Option<(String, usize)>,
    remove: Option<String>,
}

struct ProfileOrderListActions
{
    activation: Option<(String, bool)>,
    reorder: Option<Vec<String>>,
    pending_removal: Option<String>,
    focus: Option<(String, bool)>,
    details: Option<String>,
    separator: SeparatorActions,
}

impl SanAndreasModUi
{
    fn apply_profile_order_list_actions(&mut self, actions: ProfileOrderListActions)
    {
        if let Some((mod_id, enabled)) = actions.activation
        {
            let activation = if enabled {
                ProfileModActivation::Enabled
            } else {
                ProfileModActivation::Disabled
            };
            self.set_mod_activation(&mod_id, activation);
        }
        if let Some(ordered_ids) = actions.reorder
        {
            self.reorder_profile_mods(ordered_ids);
        }
        if let Some(mod_id) = actions.pending_removal
        {
            self.request_remove_mod(&mod_id);
        }
        if let Some((mod_id, conflicts_only)) = actions.focus
        {
            let focus = if conflicts_only {
                ContentFocus::ConflictsOnly
            } else {
                ContentFocus::AllFiles
            };
            self.focus_mod_in_content(&mod_id, focus);
        }
        if let Some(mod_id) = actions.details
        {
            self.open_mod_details(&mod_id);
        }
        self.separator_edit = actions.separator.edit;
        if let Some(id) = actions.separator.start_edit
        {
            let name = self
                .separators
                .iter()
                .find(|sep| sep.id == id)
                .map(|sep| sep.name.clone())
                .unwrap_or_default();
            self.separator_edit = Some((id, name));
        }
        if let Some(id) = actions.separator.collapse
        {
            self.toggle_separator_collapsed(&id);
        }
        if let Some((id, name)) = actions.separator.rename
        {
            self.rename_separator(&id, name);
        }
        if let Some((id, position)) = actions.separator.movement
        {
            self.move_separator(&id, position);
        }
        if let Some(id) = actions.separator.remove
        {
            self.remove_separator(&id);
        }
    }
}
impl SanAndreasModUi
{
    /// Per-profile install-root overrides (disable or retarget a single root),
    /// previously reachable only via `profile-root`/`profile-root-target`.
    fn profile_root_overrides_panel(&mut self, ui: &mut egui::Ui, entries: &[ProfileModEntry])
    {
        let mods = self.state.mods.to_vec();
        let has_any = entries.iter().any(|entry| {
            mods.iter()
                .any(|item| item.config.id == entry.id && !item.config.install_roots.is_empty())
        });
        if !has_any
        {
            return;
        }
        ui.separator();
        ui.heading("Per-Profile Install Root Overrides");
        ui.label("Disable or retarget individual install roots for this profile without editing the mod.");
        for entry in entries
        {
            let Some(item) = mods.iter().find(|item| item.config.id == entry.id) else {
                continue;
            };
            if item.config.install_roots.is_empty()
            {
                continue;
            }
            egui::CollapsingHeader::new(format!(
                "{} — {} roots",
                entry.id,
                item.config.install_roots.len()
            ))
            .id_salt(format!("root_overrides_{}", entry.id))
            .show(ui, |ui| {
                for root in &item.config.install_roots
                {
                    self.profile_root_override_row(ui, &entry.id, entry, root);
                }
            });
        }
    }

    fn profile_root_override_row(
        &mut self,
        ui: &mut egui::Ui,
        mod_id: &str,
        entry: &ProfileModEntry,
        root: &ModInstallRootJson,
    )
    {
        let key = format!("{mod_id}#{}", root.source);
        // The same lookup a run makes, so the panel shows what deploys.
        let override_entry = ProfileRootOverride::for_root(&entry.root_overrides, &root.source);
        let mut enabled = override_entry
            .and_then(|override_value| override_value.enabled)
            .unwrap_or(root.enabled);
        let effective_target = override_entry
            .and_then(|override_value| override_value.target.clone())
            .unwrap_or_else(|| root.target.clone());
        let mut enabled_changed = false;
        let mut save_target = None;
        // Borrow the edit buffer up front so the closure never touches `self`.
        let target_buf = self
            .profile_panel.root_target_edits
            .entry(key.clone())
            .or_insert(effective_target);
        ui.horizontal(|ui| {
            enabled_changed = ui
                .checkbox(&mut enabled, "")
                .on_hover_text("Enable this install root for this profile")
                .changed();
            ui.label(&root.source);
            ui.label("→");
            ui.add_sized(
                [ROOT_OVERRIDE_TARGET_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(target_buf),
            );
            if ui
                .button("Retarget")
                .on_hover_text("Point this root at a different game target for this profile")
                .clicked()
            {
                save_target = Some(target_buf.clone());
            }
        });
        if enabled_changed
        {
            let state = ProfileRootEnabledState::from_bool(enabled);
            self.set_profile_root_enabled(ProfileRootToggle { mod_id, source: &root.source, state });
        }
        if let Some(target) = save_target
        {
            self.save_profile_root_target(ProfileRootTargetEdit { mod_id, source: &root.source, target: &target });
            self.profile_panel.root_target_edits.remove(&key);
        }
    }
}

impl SanAndreasModUi
{
    pub(super) fn mods_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Library");
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Imported mods", value: &self.state.mods.len().to_string() });
            summary_tile(ui, SummaryTile { label: "Selected", value: &self.state.mods.iter().filter(|item| item.in_selected_profile).count().to_string() });
            summary_tile(ui, SummaryTile { label: "Install roots", value: &self.state.mods.iter().map(|item| item.config.install_roots.len()).sum::<usize>().to_string() });
        });        ui.label(
            "Review imported packages, edit install roots, and select mods for the active profile.",
        );
        ui.separator();
        if self.state.mods.is_empty()
        {
            ui.label("No imported mods.");
            if ui.button("Import a mod").clicked()
            {
                self.tab = UiTab::Import;
            }
            return;
        }
        egui::ScrollArea::vertical().show(ui, |ui| {
            for item in self.state.mods.clone()
            {
                self.mod_config_card(ui, &item);
                ui.add_space(CARD_VERTICAL_GAP);
            }
        });
    }
}

impl SanAndreasModUi
{
    pub(super) fn mod_config_card(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        ui.group(|ui| {
            self.mod_config_card_header(ui, item);
            let path_display = item.path.display().to_string();
            ui.monospace(format!("config: {path_display}"));
            ui.monospace(format!("package: {}", item.config.package.display()));
            if let Some(source_root) = &item.config.source_root
            {
                ui.monospace(format!("library files: {}", source_root.display()));
            }
            ui.separator();
            ui.strong("Install locations");
            if item.config.install_roots.is_empty()
            {
                ui.label("No install roots were detected. Review this package before running it.");
            }
            for (idx, root) in item.config.install_roots.iter().enumerate()
            {
                self.mod_install_root_editor(ui, item, idx, root);
            }
        });
    }
}

impl SanAndreasModUi
{
    fn mod_install_root_editor(
        &mut self,
        ui: &mut egui::Ui,
        item: &ModConfigItem,
        root_index: usize,
        root: &ModInstallRootJson,
    )
    {
        let key = mod_root_edit_key(&item.path, root_index);
        let mut save_root = None;
        let edit = self
            .mod_root_edits
            .entry(key.clone())
            .or_insert_with(|| root.clone());
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut edit.enabled, "enabled");
                ui.checkbox(&mut edit.optional, "optional");
                ui.label(format!("root {root_index}"));
            });
            ui.horizontal(|ui| {
                ui.label("source");
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut edit.source),
                );
                ui.label("target");
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut edit.target),
                );
            });
            ui.horizontal(|ui| {
                ui.label("kind");
                install_kind_combo(ui, &key, &mut edit.kind);
                if ui.button("Save root").clicked()
                {
                    save_root = Some(edit.clone());
                }
                if ui.button("Reset").clicked()
                {
                    *edit = root.clone();
                }
            });
        });
        if let Some(updated) = save_root
        {
            // Keep the in-progress edit on failure so a rejected source/target can
            // be corrected instead of silently reverting.
            if self.should_save_mod_install_root(&item.path, root_index, updated)
            {
                self.mod_root_edits.remove(&key);
            }
        }
    }
}

fn mod_root_edit_key(path: &Path, root_index: usize) -> String
{
    return format!("{}#{root_index}", path.display());
}

/// The preset color-label palette for mod annotations (name → swatch), mirroring
/// MO2's color labels. Names are what get persisted.
const MOD_COLORS: [(&str, egui::Color32); 7] = [
    ("red", egui::Color32::from_rgb(210, 80, 80)),
    (
        "orange",
        egui::Color32::from_rgb(ASI_BADGE_RED, ASI_BADGE_GREEN, ASI_BADGE_BLUE),
    ),
    ("yellow", egui::Color32::from_rgb(210, 190, 80)),
    (
        "green",
        egui::Color32::from_rgb(
            RUNNING_STATUS_RED,
            RUNNING_STATUS_GREEN,
            RUNNING_STATUS_BLUE,
        ),
    ),
    (
        "blue",
        egui::Color32::from_rgb(
            MODLOADER_BADGE_RED,
            MODLOADER_BADGE_GREEN,
            MODLOADER_BADGE_BLUE,
        ),
    ),
    ("purple", egui::Color32::from_rgb(170, 120, 210)),
    ("gray", egui::Color32::from_rgb(150, 150, 150)),
];

/// Resolve a stored color-label name to its swatch color.
fn meta_color(name: &str) -> Option<egui::Color32>
{
    return MOD_COLORS
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, color)| *color);
}

/// An action a separator header row can request.
#[derive(Clone, Copy)]
enum SeparatorAction
{
    ToggleCollapse,
    StartEdit,
    Commit,
    Remove,
    MoveUp,
    MoveDown,
}

/// Render one separator (group divider) row: collapse toggle, name or rename
/// field, and move/remove controls. Returns the action the user requested.
struct SeparatorHeaderState<'a>
{
    collapsed: bool,
    editing: bool,
    buf: &'a mut String,
}
fn mod_row_drop_release(
    ui: &egui::Ui,
    row: &egui::Response,
    row_zone: &egui::Response,
    idx: usize,
) -> Option<(usize, usize)>
{
    let payload = row_zone.dnd_release_payload::<usize>()?;
    let center_y = row.rect.center().y;
    let pointer_y = ui
        .input(|input| input.pointer.interact_pos().map(|pos| pos.y))
        .unwrap_or(center_y);
    let drop_index = if pointer_y < center_y { idx } else { idx + 1 };
    return Some((*payload, drop_index));
}
fn draw_mod_row_drop_hover(ui: &egui::Ui, row: &egui::Response, row_zone: &egui::Response)
{
    if row_zone.dnd_hover_payload::<usize>().is_none()
    {
        return;
    }
    let center_y = row.rect.center().y;
    let pointer_y = ui
        .input(|input| input.pointer.interact_pos().map(|pos| pos.y))
        .unwrap_or(center_y);
    let line_y = if pointer_y < center_y {
        row.rect.top()
    } else {
        row.rect.bottom()
    };
    let selection_stroke =
        egui::Stroke::new(DROP_TARGET_STROKE_WIDTH, ui.visuals().selection.bg_fill);
    ui.painter()
        .hline(row.rect.x_range(), line_y, selection_stroke);
}
enum SeparatorEditState
{
    Editing,
    Idle,
}

impl SeparatorEditState
{
    fn from_editing(editing: bool) -> Self
    {
        return if editing
        {
            Self::Editing
        }
        else
        {
            Self::Idle
        };
    }
}

fn update_separator_edit_buffer(state: SeparatorEditState, current: Option<&mut (String, String)>, buf: &str)
{
    if matches!(state, SeparatorEditState::Idle)
    {
        return;
    }
    let Some((_, name)) = current else {
        return;
    };
    *name = buf.to_string();
}
fn separator_header(
    ui: &mut egui::Ui,
    separator: &Separator,
    state: SeparatorHeaderState<'_>,
) -> Option<SeparatorAction>
{
    let mut action = None;
    ui.horizontal(|ui| {
        if ui
            .small_button(if state.collapsed { "▶" } else { "▼" })
            .on_hover_text("Collapse or expand this section")
            .clicked()
        {
            action = Some(SeparatorAction::ToggleCollapse);
        }
        if state.editing
        {
            let response =
                ui.add(egui::TextEdit::singleline(state.buf).desired_width(SEPARATOR_EDIT_WIDTH));
            let committed_with_enter =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let save_clicked = ui.small_button("✔").on_hover_text("Save name").clicked();
            if save_clicked || committed_with_enter
            {
                action = Some(SeparatorAction::Commit);
            }
        }
        else
        {
            ui.strong(format!("═══  {}  ═══", separator.name));
            if ui.small_button("✎").on_hover_text("Rename").clicked()
            {
                action = Some(SeparatorAction::StartEdit);
            }
        }
        if ui
            .small_button("▲")
            .on_hover_text("Move divider up")
            .clicked()
        {
            action = Some(SeparatorAction::MoveUp);
        }
        if ui
            .small_button("▼")
            .on_hover_text("Move divider down")
            .clicked()
        {
            action = Some(SeparatorAction::MoveDown);
        }
        if ui
            .small_button("✕")
            .on_hover_text("Remove divider")
            .clicked()
        {
            action = Some(SeparatorAction::Remove);
        }
    });
    return action;
}

/// The set of mod display indices hidden inside a collapsed separator section
/// (from the separator's slot up to the next separator, or the end).
fn collapsed_hidden_indices(
    separators: &[Separator],
    collapsed: &std::collections::BTreeSet<String>,
    count: usize,
) -> std::collections::BTreeSet<usize>
{
    let mut positions: Vec<usize> = separators.iter().map(|sep| sep.position).collect();
    positions.sort_unstable();
    let mut hidden = std::collections::BTreeSet::new();
    for separator in separators
    {
        if collapsed.contains(&separator.id)
        {
            let start = separator.position.min(count);
            let end = positions
                .iter()
                .copied()
                .find(|&position| position > separator.position)
                .unwrap_or(count)
                .min(count);
            for index in start..end
            {
                hidden.insert(index);
            }
        }
    }
    return hidden;
}

/// A fixed-width, vertically-centred table cell, so the mod list's columns line
/// up row-to-row instead of drifting with each row's content.
fn table_cell(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui))
{
    let cell_size = egui::vec2(width, ROW_HEIGHT);
    ui.allocate_ui_with_layout(
        cell_size,
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| add(ui),
    );
}

/// Return a copy of `ids` with the entry at `from` moved so it lands at index
/// `to`. Out-of-range indices are clamped, so callers can pass a raw drop slot
/// or a typed priority without extra bounds checks.
fn move_in_list(ids: &[String], from: usize, to: usize) -> Vec<String>
{
    let mut ids = ids.to_vec();
    if from >= ids.len()
    {
        return ids;
    }
    let item = ids.remove(from);
    let to = to.min(ids.len());
    ids.insert(to, item);
    return ids;
}

/// The install-root kinds the planner understands. Selecting from this list
/// replaces free-text entry, so a root cannot be saved with a kind that later
/// fails manifest validation. An unrecognized existing value (e.g. a legacy
/// alias) still displays and is preserved until the user picks a new one.
const INSTALL_KIND_OPTIONS: [&str; 13] = [
    "modloader",
    "cleo",
    "cleo_text",
    "cleo_plugins",
    "cleo_modules",
    "cleo_saves",
    "asi",
    "plugin",
    "scripts",
    "bootstrap",
    "runtime",
    "direct",
    "direct_managed",
];

fn install_kind_combo(ui: &mut egui::Ui, id_source: &str, kind: &mut String)
{
    egui::ComboBox::from_id_salt(format!("kind_{id_source}"))
        .selected_text(kind.clone())
        .width(PROFILE_COMBO_WIDTH)
        .show_ui(ui, |ui| {
            for option in INSTALL_KIND_OPTIONS
            {
                ui.selectable_value(kind, option.to_string(), option);
            }
        });
}

impl SanAndreasModUi
{
    pub(super) fn mod_config_card_header(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let display = self.mod_display(&item.config.id);
        ui.horizontal(|ui| {
            ui.heading(&display.title)
                .on_hover_text(format!("id: {}", item.config.id));
            ui.separator();
            ui.label(format!(
                "{} install locations",
                item.config.install_roots.len()
            ));
            ui.label(if item.in_selected_profile {
                "selected"
            } else {
                "not selected"
            });
            if should_add_mod_to_profile(ui, item)
            {
                self.add_mod_to_profile(&item.config.id);
            }
            if ui
                .button("Export .wrap…")
                .on_hover_text(
                    "Write this mod's library files and install roots into a .wrap package that \
                     re-analyzes with the same layout",
                )
                .clicked()
            {
                self.export_mod_wrap(&item.config.id);
            }
            if ui
                .button("Remove from manager")
                .on_hover_text("Remove this mod's config and library; its folders move to trash")
                .clicked()
            {
                self.request_remove_library_mod(&item.config.id);
            }
        });
    }
}

impl SanAndreasModUi
{
    /// The SA-native "Data tab": what the selected profile actually materializes,
    /// grouped by category (ModLoader / CLEO / ASI / direct resources) with the
    /// load-order winner for every file and the mods it overwrites.
    pub(super) fn content_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Content");
        ui.label(
            "Everything the selected profile materializes, by San Andreas category, with the \
             load-order winner for each file. Later mods (lower in the load order) overwrite earlier ones. \
             A per-file winner override can change what a run copies; the mod's Conflicts tab, \
             `conflicts` and `explain` show the effective winner.",
        );
        ui.separator();

        let mut rescan = false;
        ui.horizontal(|ui| {
            rescan = ui
                .button("Scan / refresh")
                .on_hover_text("Read every enabled mod's files and rebuild the conflict index")
                .clicked();
            ui.separator();
            ui.label(format!("Profile: {}", self.selected_profile));
        });
        if rescan
        {
            self.rescan_content();
        }

        // Take the cached index out so the filter controls can mutate `self`
        // freely while the (borrowed) index is rendered; it is restored after.
        let Some(index) = self.content.index.take() else {
            ui.add_space(DETAIL_ROW_GAP);
            ui.weak(
                "No content scanned yet. Click Scan / refresh to analyze the profile's enabled mods.",
            );
            return;
        };
        self.content_body(ui, &index);
        self.content.index = Some(index);
    }

    fn content_body(&mut self, ui: &mut egui::Ui, index: &ContentIndex)
    {
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Files", value: &index.entries.len().to_string() });
            summary_tile(ui, SummaryTile { label: "Conflicts", value: &index.conflict_count().to_string() });
            summary_tile(ui, SummaryTile { label: "Not indexed", value: &index.not_indexed.len().to_string() });
        });        if !index.not_indexed.is_empty()
        {
            ui.weak(format!(
                "Not indexed (import to the library to include): {}",
                index.not_indexed.join(", ")
            ));
        }
        ui.separator();

        // Category chips (only those with content) plus an "All" reset.
        ui.horizontal_wrapped(|ui| {
            let all_clicked = ui
                .selectable_label(
                    self.content.category.is_none(),
                    format!("All ({})", index.entries.len()),
                )
                .clicked();
            if all_clicked
            {
                self.content.category = None;
            }
            for category in ContentCategory::all()
            {
                let count = index.category_count(category);
                if count == 0
                {
                    continue;
                }
                let selected = self.content.category == Some(category);
                let category_clicked = ui
                    .selectable_label(selected, format!("{} ({count})", category.label()))
                    .clicked();
                if category_clicked
                {
                    self.content.category = Some(category);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.content.conflicts_only, "Conflicts only")
                .on_hover_text("Show only files written by more than one enabled mod");
            ui.separator();
            ui.label("Filter");
            ui.add_sized(
                [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.content.search)
                    .hint_text("target path or mod id"),
            );
        });
        ui.separator();

        let needle = self.content.search.trim().to_ascii_lowercase();
        let selected_category = self.content.category;
        let conflicts_only = self.content.conflicts_only;
        let rows: Vec<&ContentEntry> = index
            .entries
            .iter()
            .filter(|entry| selected_category.is_none_or(|cat| entry.category == cat))
            .filter(|entry| !conflicts_only || entry.is_conflict())
            .filter(|entry| {
                needle.is_empty()
                    || entry.target.to_ascii_lowercase().contains(&needle)
                    || entry
                        .providers
                        .iter()
                        .any(|id| id.to_ascii_lowercase().contains(&needle))
            })
            .collect();

        if rows.is_empty()
        {
            ui.label("No files match the current filter.");
            return;
        }
        ui.label(format!("{} files shown", rows.len()));
        if let Some(category) = selected_category
        {
            ui.weak(category.description());
        }
        ui.add_space(UI_SMALL_GAP);

        let conflict_color = ui.visuals().warn_fg_color;
        // Cloned out so the tailored viewers can borrow them inside the closure.
        let priorities = self.modloader_priorities.to_owned();
        let modloader_log = self.modloader_log.to_owned();
        let cleo_diagnostics = self.cleo_diagnostics.to_owned();
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| match selected_category
            {
                // A specific category becomes its own tailored viewer: ModLoader
                // grouped by its sandboxed mod folders, others by winning mod.
                Some(category) => content_group_view(
                    ui,
                    category,
                    &rows,
                    ContentViewContext {
                        conflict_color,
                        priorities: priorities.as_ref(),
                        modloader_log: modloader_log.as_ref(),
                        cleo_diagnostics: cleo_diagnostics.as_ref(),
                    },
                ),
                // "All" stays a single flat table across every category.
                None => content_table(ui, "content_grid_all", &rows, conflict_color),
            });
    }
}

const ROW_CAP: usize = 3000;
/// The flat "Category / Target / Winner / Overwrites" table, shared by the All
/// view and each grouped section. `id` must be unique per instance so nested
/// grids in grouped sections do not collide.
fn content_table(
    ui: &mut egui::Ui,
    id: &str,
    rows: &[&ContentEntry],
    conflict_color: egui::Color32,
)
{
    egui::Grid::new(id.to_string())
        .striped(true)
        .num_columns(CONTENT_GRID_COLUMNS)
        .min_col_width(CONTENT_GRID_MIN_COL_WIDTH)
        .show(ui, |ui| {
            ui.strong("Category");
            ui.strong("Target file");
            ui.strong("Winner");
            ui.strong("Overwrites");
            ui.end_row();
            for entry in rows.iter().take(ROW_CAP)
            {
                ui.label(entry.category.label());
                ui.monospace(&entry.target);
                if entry.is_conflict()
                {
                    ui.colored_label(conflict_color, entry.winner())
                        .on_hover_text(
                            "Load-order winner; a per-file winner override can change what a run copies",
                        );
                }
                else
                {
                    ui.label(entry.winner());
                }
                let overwritten = &entry.providers[..entry.providers.len() - 1];
                if overwritten.is_empty()
                {
                    ui.weak("—");
                }
                else
                {
                    ui.label(overwritten.join(", ")).on_hover_text(
                        "These mods' copies of this file are overwritten by the winner",
                    );
                }
                ui.end_row();
            }
        });
    if rows.len() > ROW_CAP
    {
        ui.weak(format!("{} more files not shown", rows.len() - ROW_CAP));
    }
}

/// Route a category to its tailored viewer. CLEO, ASI, and ModLoader get bespoke
/// layouts (scripts+companions; plugins vs loaders; folders by ModLoader
/// priority); everything else groups into collapsing sections by winning mod.
#[derive(Clone, Copy)]
struct ContentViewContext<'a>
{
    conflict_color: egui::Color32,
    priorities: Option<&'a ModLoaderPriorities>,
    modloader_log: Option<&'a ModLoaderLogSummary>,
    cleo_diagnostics: Option<&'a CleoDiagnostics>,
}

#[derive(Clone, Copy)]
struct ModLoaderViewContext<'a>
{
    conflict_color: egui::Color32,
    priorities: Option<&'a ModLoaderPriorities>,
    modloader_log: Option<&'a ModLoaderLogSummary>,
}
fn content_group_view(
    ui: &mut egui::Ui,
    category: ContentCategory,
    rows: &[&ContentEntry],
    context: ContentViewContext<'_>,
)
{
    match category
    {
        ContentCategory::Cleo => {
            content_cleo_view(ui, rows, context.conflict_color, context.cleo_diagnostics)
    }
        ContentCategory::Asi => content_asi_view(ui, rows, context.conflict_color),
        ContentCategory::ModLoader => content_modloader_view(
            ui,
            rows,
            ModLoaderViewContext {
                conflict_color: context.conflict_color,
                priorities: context.priorities,
                modloader_log: context.modloader_log,
            },
        ),
        _ => content_grouped(ui, category, rows, context.conflict_color),
    }
}

/// A compact "what ModLoader actually did last run" panel from `modloader.log`:
/// the version banner, and any lines that read as errors/warnings. Best-effort —
/// the log is free text — so it is framed as a reality check, not authoritative.
fn content_modloader_log_summary(
    ui: &mut egui::Ui,
    log: &ModLoaderLogSummary,
    conflict_color: egui::Color32,
)
{
    let version = log
        .version
        .as_deref()
        .map(|version| format!("Mod Loader {version}"))
        .unwrap_or_else(|| "Mod Loader".to_string());
    if log.is_clean()
    {
        ui.weak(format!(
            "Last run: {version} — loaded cleanly (no warnings or errors)."
        ));
        ui.add_space(UI_SMALL_GAP);
        return;
    }
    let header = format!(
        "Last run: {version} — {} errors, {} warnings{}",
        log.errors.len(),
        log.warnings.len(),
        if log.truncated { " (truncated)" } else { "" }
    );
    egui::CollapsingHeader::new(header)
        .id_salt("modloader_log_summary")
        .default_open(!log.errors.is_empty())
        .show(ui, |ui| {
            ui.weak(
                "Scraped from modloader/modloader.log — what ModLoader reported on the last \
                 launch. Free-text, so treat as a hint, not a guarantee.",
            );
            for line in &log.errors
            {
                ui.colored_label(conflict_color, line);
            }
            for line in &log.warnings
            {
                ui.label(line);
            }
        });
    ui.add_space(UI_SMALL_GAP);
}

/// The ModLoader viewer: one section per sandboxed folder, ordered and labeled by
/// ModLoader's own priority (from modloader.ini) — the order ModLoader itself
/// applies them in, which is independent of this manager's profile load order.
fn content_modloader_view(
    ui: &mut egui::Ui,
    rows: &[&ContentEntry],
    context: ModLoaderViewContext<'_>,
)
{
    if let Some(log) = context.modloader_log
    {
        content_modloader_log_summary(ui, log, context.conflict_color);
    }
    match context.priorities
    {
        Some(_) => {
            ui.weak(
                "ModLoader applies these folders by its own priority (higher = later = wins), \
                 from modloader/modloader.ini — separate from the profile load order.",
            );
    }
        None => {
            ui.weak(
                "modloader.ini not found, so ModLoader's per-folder priority is unknown — it will \
                 use its default. Run ModLoader once to generate it.",
            );
}
    }

    // Cross-folder conflicts: two sandbox folders that both provide the same
    // underlying asset never collide on disk, so they are invisible in the plain
    // file tables below — ModLoader resolves them by priority at runtime. Surface
    // them explicitly, since this is the conflict class the viewer exists to show.
    let effective_priorities = context.priorities.cloned().unwrap_or_default();
    let conflicts = modloader_conflicts(rows, &effective_priorities);
    if !conflicts.is_empty()
    {
        // Mergeable data files (handling.cfg, *.ide…) are soft: ModLoader combines
        // them entry-by-entry, so they collide only on overlapping entries. The
        // rest are hard: the highest-priority folder wins the whole file.
        let override_count = conflicts.iter().filter(|conflict| !conflict.mergeable).count();
        let merge_count = conflicts.len() - override_count;
        let ambiguous = conflicts
            .iter()
            .filter(|conflict| conflict.ambiguous && !conflict.mergeable)
            .count();
        let mut parts = Vec::new();
        if override_count > 0
        {
            parts.push(format!("{override_count} override"));
        }
        if merge_count > 0
        {
            parts.push(format!("{merge_count} mergeable"));
        }
        if ambiguous > 0
        {
            parts.push(format!("{ambiguous} tied"));
        }
        let header = format!("Cross-folder conflicts — {}", parts.join(", "));
        egui::CollapsingHeader::new(header)
            .id_salt("modloader_virtual_conflicts")
            .default_open(override_count > 0)
            .show(ui, |ui| {
                ui.weak(
                    "Same file provided by more than one folder. Override: the highest-priority \
                     folder wins the whole file. Mergeable: ModLoader combines entries, so folders \
                     clash only where they edit the same entry. Tied priorities are \
                     non-deterministic — give them distinct priorities to pin the winner.",
                );
                egui::Grid::new("modloader_conflict_grid")
                    .striped(true)
                    .num_columns(CONTENT_GRID_COLUMNS)
                    .show(ui, |ui| {
                        ui.strong("Asset");
                        ui.strong("Kind");
                        ui.strong("Result");
                        ui.strong("Other folders");
                        ui.end_row();
                        for conflict in &conflicts
                        {
                            ui.label(&conflict.asset);
                            let winner = conflict.winner();
                            let winner_priority = conflict
                                .contenders
                                .first()
                                .map(|contender| contender.priority)
                                .unwrap_or_default();
                            if conflict.mergeable
                            {
                                ui.weak("merge").on_hover_text(
                                    "ModLoader merges this file entry-by-entry; only entries edited \
                                     by more than one folder actually conflict.",
                                );
                                ui.label("combined").on_hover_text(
                                    "All folders' entries are kept; overlapping entries resolve by \
                                     priority.",
                                );
                            }
                            else if conflict.ambiguous
                            {
                                ui.colored_label(context.conflict_color, "override");
                                ui.colored_label(
                                    context.conflict_color,
                                    format!("{winner} (priority {winner_priority}, tied)"),
                                )
                                .on_hover_text(
                                    "Two folders share the top priority; ModLoader's winner here \
                                     is not guaranteed.",
                                );
                            }
                            else
                            {
                                ui.label("override");
                                ui.label(format!("{winner} wins (priority {winner_priority})"));
                            }
                            let others: Vec<String> = conflict.contenders[1..]
                                .iter()
                                .map(|contender| format!("{} ({})", contender.folder, contender.priority))
                                .collect();
                            if others.is_empty()
                            {
                                ui.weak("—");
                            }
                            else
                            {
                                ui.label(others.join(", "));
                            }
                            ui.end_row();
                        }
                    });
            });
    }

    // Attach each folder its effective priority (when known) and order by it,
    // so the list reads top-to-bottom the way ModLoader will apply them.
    let mut groups: Vec<(Option<i32>, String, Vec<&ContentEntry>)> =
        group_entries(ContentCategory::ModLoader, rows)
            .into_iter()
            .map(|(folder, folder_rows)| {
                let priority = context.priorities.map(|table| table.for_folder(&folder));
                (priority, folder, folder_rows)
            })
            .collect();
    groups.sort_by(|left, right| {
        left.0.unwrap_or(MODLOADER_DEFAULT_PRIORITY)
            .cmp(&right.0.unwrap_or(MODLOADER_DEFAULT_PRIORITY))
            .then_with(|| left.1.cmp(&right.1))
    });

    let default_open = groups.len() <= DEFAULT_OPEN_GROUP_LIMIT;
    for (priority, folder, folder_rows) in groups
    {
        let conflicts = folder_rows
            .iter()
            .filter(|entry| entry.is_conflict())
            .count();
        let priority_label = match priority
        {
            Some(value) => format!("priority {value}"),
            None => "priority —".to_string(),
        };
        let header = if conflicts > 0
        {
            format!(
                "{folder} — {priority_label} — {} files, {conflicts} conflicts",
                folder_rows.len()
            )
        }
        else
        {
            format!("{folder} — {priority_label} — {} files", folder_rows.len())
        };
        egui::CollapsingHeader::new(header)
            .id_salt(format!("modloader_folder_{folder}"))
            .default_open(default_open)
            .show(ui, |ui| {
                content_table(
                    ui,
                    &format!("modloader_grid_{folder}"),
                    &folder_rows,
                    context.conflict_color,
                );
            });
    }
}

/// One collapsing section per group (ModLoader mod folder, or winning mod for
/// other categories), each carrying its own file table and a conflict count.
fn content_grouped(
    ui: &mut egui::Ui,
    category: ContentCategory,
    rows: &[&ContentEntry],
    conflict_color: egui::Color32,
)
{
    let groups = group_entries(category, rows);
    // Open every section when there are only a handful, so small profiles read at
    // a glance; collapse by default once the list would get long.
    let default_open = groups.len() <= DEFAULT_OPEN_GROUP_LIMIT;
    for (label, group_rows) in groups
    {
        let conflicts = group_rows
            .iter()
            .filter(|entry| entry.is_conflict())
            .count();
        let header = if conflicts > 0
        {
            format!(
                "{label} — {} files, {conflicts} conflicts",
                group_rows.len()
            )
        }
        else
        {
            format!("{label} — {} files", group_rows.len())
        };
        egui::CollapsingHeader::new(header)
            .id_salt(format!("content_group_{}_{label}", category.short_label()))
            .default_open(default_open)
            .show(ui, |ui| {
                content_table(
                    ui,
                    &format!("content_grid_{}_{label}", category.short_label()),
                    &group_rows,
                    conflict_color,
                );
            });
    }
}

/// The CLEO viewer: an installed-folder health panel (blacklisted plugins, text
/// key conflicts, per-script missing-plugin/capability issues), then each script
/// listed with its `.ini`/`.fxt`/data companions, then loose files.
fn content_cleo_view(
    ui: &mut egui::Ui,
    rows: &[&ContentEntry],
    conflict_color: egui::Color32,
    diagnostics: Option<&CleoDiagnostics>,
)
{
    if let Some(diagnostics) = diagnostics
    {
        content_cleo_diagnostics(ui, diagnostics, conflict_color);
    }
    let view = cleo_view(rows);
    if !view.plugins.is_empty()
    {
        ui.strong(format!("{} plugin modules (.cleo)", view.plugins.len()));
        ui.weak("CLEO5 loads these from CLEO/cleo_plugins. Scripts may require a matching plugin (e.g. SA.IniFiles).");
        content_table(ui, "cleo_plugins_grid", &view.plugins, conflict_color);
        ui.add_space(CARD_VERTICAL_GAP);
    }
    ui.strong(format!("{} scripts", view.scripts.len()));
    egui::Grid::new("cleo_scripts_grid")
        .striped(true)
        .num_columns(CONTENT_GRID_COLUMNS)
        .min_col_width(CONTENT_GRID_MIN_COL_WIDTH)
        .show(ui, |ui| {
            ui.strong("Script");
            ui.strong("Winner");
            ui.strong("Companions");
            ui.strong("Overwrites");
            ui.end_row();
            for script in &view.scripts
            {
                ui.monospace(&script.script.target);
                if script.script.is_conflict()
                {
                    ui.colored_label(conflict_color, script.script.winner())
                        .on_hover_text("Another mod ships a script with the same file name");
                }
                else
                {
                    ui.label(script.script.winner());
                }
                if script.companions.is_empty()
                {
                    ui.weak("—");
                }
                else
                {
                    let names: Vec<&str> = script
                        .companions
                        .iter()
                        .map(|companion| base_name(&companion.target))
                        .collect();
                    let full: Vec<&str> = script
                        .companions
                        .iter()
                        .map(|companion| companion.target.as_str())
                        .collect();
                    ui.label(names.join(", ")).on_hover_text(full.join("\n"));
                }
                let overwritten = &script.script.providers[..script.script.providers.len() - 1];
                if overwritten.is_empty()
                {
                    ui.weak("—");
                }
                else
                {
                    ui.label(overwritten.join(", "));
                }
                ui.end_row();
            }
        });
    if !view.loose.is_empty()
    {
        ui.add_space(CARD_VERTICAL_GAP);
        ui.strong(format!(
            "{} loose files (no matching script)",
            view.loose.len()
        ));
        content_table(ui, "cleo_loose_grid", &view.loose, conflict_color);
    }
}

/// The installed-CLEO health panel shown atop the CLEO viewer — what the actual
/// game folder's CLEO setup will do (from the last content scan), as opposed to
/// the profile plan the rest of the viewer shows. Hidden when there is nothing to
/// report.
fn content_cleo_diagnostics(
    ui: &mut egui::Ui,
    diagnostics: &CleoDiagnostics,
    conflict_color: egui::Color32,
)
{
    if diagnostics.is_empty()
    {
        return;
    }
    egui::CollapsingHeader::new("CLEO health (installed game folder)")
        .id_salt("cleo_health")
        .default_open(true)
        .show(ui, |ui| {
            if !diagnostics.blacklisted_plugins.is_empty()
            {
                ui.colored_label(
                    conflict_color,
                    format!(
                        "{} blacklisted plugin(s) — legacy, superseded by SA.*, will not load:",
                        diagnostics.blacklisted_plugins.len()
                    ),
                );
                for name in &diagnostics.blacklisted_plugins
                {
                    ui.monospace(format!("    {name}"));
                }
            }
            if !diagnostics.fxt_conflicts.is_empty()
            {
                ui.colored_label(
                    conflict_color,
                    format!(
                        "{} text key conflict(s) — same GXT key in multiple .fxt (last wins):",
                        diagnostics.fxt_conflicts.len()
                    ),
                );
                for conflict in &diagnostics.fxt_conflicts
                {
                    ui.label(format!(
                        "    {}: {}",
                        conflict.key,
                        conflict.files.join(", ")
                    ));
                }
            }
            if !diagnostics.script_issues.is_empty()
            {
                ui.strong(format!(
                    "{} script(s) with dependencies / elevated access:",
                    diagnostics.script_issues.len()
                ));
                for issue in &diagnostics.script_issues
                {
                    let mut parts = Vec::new();
                    if !issue.missing_plugins.is_empty()
                    {
                        parts.push(format!("MISSING {}", issue.missing_plugins.join(", ")));
                    }
                    if !issue.capabilities.is_empty()
                    {
                        parts.push(format!("elevated: {}", issue.capabilities.join(", ")));
                    }
                    let text = format!("    {}: {}", issue.script, parts.join("; "));
                    if issue.missing_plugins.is_empty()
                    {
                        ui.label(text);
                    }
                    else
                    {
                        ui.colored_label(conflict_color, text);
                    }
                }
            }
        });
    ui.add_space(CARD_VERTICAL_GAP);
}

/// The last path segment of a forward-slash target (its file name).
fn base_name(target: &str) -> &str
{
    return target.rsplit('/').next().unwrap_or(target);
}

/// The ASI viewer: plugins, then the loader/proxy DLLs that boot them, then any
/// other files — so a clashing loader is obvious versus a duplicate plugin.
fn content_asi_view(ui: &mut egui::Ui, rows: &[&ContentEntry], conflict_color: egui::Color32)
{
    let view = asi_view(rows);
    ui.strong(format!("{} ASI plugins", view.plugins.len()));
    if view.plugins.is_empty()
    {
        ui.weak("No .asi plugins in this profile.");
    }
    else
    {
        content_table(ui, "asi_plugins_grid", &view.plugins, conflict_color);
    }
    if !view.loaders.is_empty()
    {
        ui.add_space(CARD_VERTICAL_GAP);
        ui.strong(format!("{} loader / proxy DLLs", view.loaders.len()));
        ui.weak("These hook the game to load ASI plugins (e.g. Ultimate ASI Loader). Normally only one should win.");
        content_table(ui, "asi_loaders_grid", &view.loaders, conflict_color);
    }
    if !view.other.is_empty()
    {
        ui.add_space(CARD_VERTICAL_GAP);
        ui.strong(format!("{} other files", view.other.len()));
        content_table(ui, "asi_other_grid", &view.other, conflict_color);
    }
}

/// The ModLoader mod folder a materialized target belongs to: the segment right
/// after a `modloader` segment, when there is a path component beneath it (so a
/// loose file at `modloader/` isn't mistaken for a mod folder). Reserved
/// dot-folders (`.data`, …) yield `None`.
fn modloader_folder_of(target: &str) -> Option<String>
{
    let mut segments = target.split('/');
    while let Some(segment) = segments.next()
    {
        if segment.eq_ignore_ascii_case("modloader")
        {
            let folder = segments.next()?;
            if folder.starts_with('.')
            {
                return None;
            }
            segments.next()?; // require a component beneath the folder
            return Some(folder.to_string());
        }
    }
    return None;
}
/// Thumbnail size and panel-rows used by the mod-details window.
const THUMBNAIL_WIDTH: f32 = 220.0;
const THUMBNAIL_HEIGHT: f32 = 150.0;
const MOD_CONFIG_ROWS: usize = 6;
const MIN_PROVIDERS: usize = 2;
const CONFIDENCE_PERCENT: f32 = 100.0;
const HALF: f32 = 2.0;

/// Option groups the import detected: the content is installed only when a
/// group is chosen at import, so the mod's roots alone can look incomplete.
fn mod_details_option_groups(ui: &mut egui::Ui, options: &[String])
{
    if options.is_empty()
    {
        return;
    }
    ui.separator();
    ui.strong("Option groups");
    ui.weak("Choose one at import (--include); their content is not installed otherwise.");
    for line in option_tree_lines(options)
    {
        ui.monospace(line);
    }
}

/// Readme load-after constraints the solver consumes, with their evidence.
fn mod_details_readme_order(ui: &mut egui::Ui, order: &[ReadmeOrderEntry])
{
    if order.is_empty()
    {
        return;
    }
    ui.separator();
    ui.strong("Readme load order");
    for entry in order
    {
        ui.monospace(format!("{} `{}`", entry.kind, entry.target))
            .on_hover_text(&entry.evidence);
    }
}

/// Notes recorded at import: risks, context hints and readme insights.
fn mod_details_analysis_notes(ui: &mut egui::Ui, notes: &[String])
{
    if notes.is_empty()
    {
        return;
    }
    ui.separator();
    egui::CollapsingHeader::new(format!("Analysis notes ({})", notes.len()))
        .id_salt("mod_analysis_notes")
        .default_open(false)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for note in notes
                    {
                        ui.monospace(note);
                    }
                });
        });
}

struct StepChoice
{
    provider: Option<String>,
    cleared: bool,
}

impl SanAndreasModUi
{

    /// The per-mod info window (MO2's Mod Info dialog): Files / Conflicts / Install
    /// roots / Readme for one mod. Shown as a floating, closable window.
    pub(super) fn mod_details_window(&mut self, ctx: &egui::Context)
    {
        let Some((id, mut tab, needs_versions)) = self.mod_info.as_ref().map(|details| {
            (
                details.id.clone(),
                details.tab,
                details.tab == ModDetailsTab::Versions && details.versions.is_none(),
            )
        }) else {
            return;
        };
        if needs_versions
        {
            self.load_mod_versions(&id);
        }
        let page_url = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.update_source.as_ref())
            .and_then(|source| source.page_url.clone())
            .filter(|url| url.starts_with("https://") || url.starts_with("http://"));
        let update = self
            .content
            .updates
            .as_ref()
            .and_then(|map| map.get(&id))
            .cloned();
        let update_source = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.update_source.clone());
        let source_kind = update_source.as_ref().map(|source| source.kind.clone());
        let source_confirmed = update_source
            .as_ref()
            .map(|source| source.confirmed)
            .unwrap_or(false);
        let compat = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .and_then(|item| item.config.game_compatibility.clone())
            .map(|compatibility| (compatibility.origin, compatibility.confirmed));
        let mut open = true;
        let details_title = self.mod_display(&id).title;
        egui::Window::new(format!("Mod: {details_title}"))
            .id(egui::Id::new("mod_details_window"))
            .open(&mut open)
            .resizable(true)
            .default_size([MOD_CONFIG_PANEL_HEIGHT, MOD_CONFIG_PANEL_WIDTH])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut tab, ModDetailsTab::Overview, "Overview");
                    ui.selectable_value(&mut tab, ModDetailsTab::Files, "Files");
                    ui.selectable_value(&mut tab, ModDetailsTab::Conflicts, "Conflicts");
                    ui.selectable_value(&mut tab, ModDetailsTab::Roots, "Install roots");
                    ui.selectable_value(&mut tab, ModDetailsTab::Versions, "Versions");
                    ui.selectable_value(&mut tab, ModDetailsTab::Steps, "Manual steps");
                    ui.selectable_value(&mut tab, ModDetailsTab::Readme, "Readme");
                    ui.selectable_value(&mut tab, ModDetailsTab::Notes, "Notes");
                });
                ui.horizontal(|ui| {
                    if let Some(url) = page_url.as_ref()
                    {
                        if ui.link("Open page").on_hover_text(url.as_str()).clicked()
                        {
                            ui.ctx()
                                .open_url(egui::OpenUrl::new_tab(url.clone()));
                        }
                        if ui.small_button("Copy link").clicked()
                        {
                            ui.ctx().copy_text(url.clone());
                        }
                    }
                    match &source_kind
                    {
                        None =>
                        {
                            if ui
                                .small_button("Detect source")
                                .on_hover_text(
                                    "Scan this mod's readmes and notes for a Nexus/GitHub link",
                                )
                                .clicked()
                            {
                                self.detect_update_source_now(&id);
                            }
                        }
                        Some(kind) =>
                        {
                            ui.weak(format!(
                                "source: {kind}{}",
                                if source_confirmed { "" } else { " (unconfirmed)" }
                            ));
                            if !source_confirmed
                                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                                && ui
                                    .small_button("Confirm")
                                    .on_hover_text(
                                        "Allow update checks to query this source",
                                    )
                                    .clicked()
                            {
                                self.confirm_source_for_mod(&id);
                            }
                        }
                    }
                    match &compat
                    {
                        None =>
                        {
                            if ui
                                .small_button("Detect compat")
                                .on_hover_text(
                                    "Read the mod's readmes for game-version statements \
                                     (stored unconfirmed, warn-only)",
                                )
                                .clicked()
                            {
                                self.detect_mod_compat(&id);
                            }
                        }
                        Some((origin, confirmed)) =>
                        {
                            ui.weak(format!(
                                "compat: {origin}{}",
                                if *confirmed { "" } else { " (unconfirmed)" }
                            ));
                            if ui
                                .small_button("Clear compat")
                                .on_hover_text("Remove the stored game-version ranges")
                                .clicked()
                            {
                                self.clear_mod_compat(&id);
                            }
                        }
                    }
                    if let Some(badge) = &update
                    {
                        if badge.own
                        {
                            let color = ui.visuals().warn_fg_color;
                            ui.colored_label(
                                color,
                                format!(
                                    "Update available{}",
                                    badge
                                        .latest
                                        .as_ref()
                                        .map(|latest| format!(": {latest}"))
                                        .unwrap_or_default()
                                ),
                            );
                            if ui
                                .button("Update…")
                                .on_hover_text(
                                    "Review this mod's update plan, then download and re-import it",
                                )
                                .clicked()
                            {
                                self.plan_update_mod(&id);
                            }
                        }
                        if !badge.dependencies.is_empty()
                        {
                            ui.weak(format!(
                                "Dependency updates: {}",
                                badge.dependencies.join(", ")
                            ));
                        }
                    }
                });
                ui.separator();
                match tab
                {
                    ModDetailsTab::Overview => self.mod_details_overview_tab(ui, &id),
                    ModDetailsTab::Files => self.mod_details_files_tab(ui),
                    ModDetailsTab::Conflicts => self.mod_details_conflicts_tab(ui, &id),
                    ModDetailsTab::Roots => self.mod_details_roots_tab(ui, &id),
                    ModDetailsTab::Versions => self.mod_details_versions_tab(ui, &id),
                    ModDetailsTab::Steps => self.mod_details_steps_tab(ui, &id),
                    ModDetailsTab::Readme => self.mod_details_readme_tab(ui, &id),
                    ModDetailsTab::Notes => self.mod_details_notes_tab(ui, &id),
                }
            });
        if let Some(info) = self.mod_info.as_mut()
        {
            info.tab = tab;
        }
        if !open
        {
            self.mod_info = None;
        }
    }
}


impl SanAndreasModUi
{

    fn mod_details_overview_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let display = self.mod_display(id);
        let texture = display
            .thumbnail_path
            .as_deref()
            .and_then(|path| self.thumbnails.get_or_load(ui.ctx(), path))
            .map(|texture| texture.id());
        ui.horizontal(|ui| {
            if let Some(texture) = texture
            {
                let size = egui::vec2(THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT);
                let sized = egui::load::SizedTexture::new(texture, size);
                ui.add(egui::Image::new(sized));
            }
            ui.vertical(|ui| {
                ui.heading(&display.title);
                if let Some(author) = display.author.as_deref()
                {
                    ui.label(format!("by {author}"));
                }
                if let Some(version) = display.version.as_deref()
                {
                    ui.weak(format!("version {version}"));
                }
                if let Some(url) = display.page_url.as_deref()
                {
                    if ui.link("Open page").on_hover_text(url).clicked()
                    {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(url.to_string()));
                    }
                }
                if let Some(summary) = display.summary.as_deref()
                {
                    ui.label(summary);
                }
            });
        });
        ui.horizontal(|ui| {
            if ui
                .button("Refresh metadata")
                .on_hover_text(
                    "Re-read the package/readme and, for a confirmed Nexus/GitHub source, \
                     fetch the hosted name, description and picture",
                )
                .clicked()
            {
                self.refresh_mod_metadata(ui.ctx(), id);
            }
            ui.weak(format!("source: {}", display.title_source));
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .max_height(MOD_CONFIG_PANEL_HEIGHT / HALF)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if let Some(description) = display.description.as_deref()
                {
                    ui.label(egui::RichText::new(description));
                }
                else
                {
                    ui.weak(
                        "No description yet. Refresh metadata to read the package readme or \
                         fetched hosted page, or add one below.",
                    );
                }
            });
        ui.separator();
        let mut name = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.display_name.clone())
            .unwrap_or_default();
        let mut summary = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.summary.clone())
            .unwrap_or_default();
        let mut description = self
            .mod_info
            .as_ref()
            .map(|details| details.edits.description.clone())
            .unwrap_or_default();
        let mut save = false;
        ui.collapsing("Edit name and description", |ui| {
            ui.label("Name");
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(f32::INFINITY));
            ui.label("Summary");
            ui.add(egui::TextEdit::singleline(&mut summary).desired_width(f32::INFINITY));
            ui.label("Description");
            ui.add(
                egui::TextEdit::multiline(&mut description)
                    .desired_rows(MOD_CONFIG_ROWS)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("Save").clicked()
            {
                save = true;
            }
            ui.weak("Empty fields fall back to the fetched/local metadata.");
        });
        if save
        {
            self.set_mod_presentation(id, name.clone(), summary.clone(), description.clone());
            if let Some(details) = self.mod_info.as_mut()
            {
                details.edits.display_name = name;
                details.edits.summary = summary;
                details.edits.description = description;
            }
        }
    }
}


impl SanAndreasModUi
{

    fn mod_details_files_tab(&mut self, ui: &mut egui::Ui)
    {
        let Some(details) = &self.mod_info else {
            return;
        };
        match &details.source_root
        {
            Some(root) => {
                ui.weak(format!("Library: {}", root.display()));
            }
            None => {
                ui.weak("Not extracted to the library — file list unavailable.");
            }
        }
        ui.label(format!("{} files", details.files.len()));
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for file in details.files.iter().take(MAX_LOG_PREVIEW_BYTES)
                {
                    ui.monospace(file);
                }
                if details.files.len() > MAX_LOG_PREVIEW_BYTES
                {
                    ui.weak(format!(
                        "{} more not shown",
                        details.files.len() - MAX_LOG_PREVIEW_BYTES
                    ));
                }
            });
    }
}


impl SanAndreasModUi
{

    /// Captured rollback versions of this mod's library source, newest first.
    /// Restoring captures the current version first, so each rollback is itself
    /// reversible.
    fn mod_details_versions_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(details) = self.mod_info.as_ref() else {
            return;
        };
        let Some(versions) = details.versions.as_ref() else {
            ui.label("Loading captured versions...");
            return;
        };
        if versions.is_empty()
        {
            ui.label(
                "No captured versions yet. One is captured before an update replaces the \
                 imported source, so old releases can be restored here.",
            );
            return;
        }
        ui.label(format!(
            "{} captured version(s); restoring captures the current version first.",
            versions.len()
        ));
        let mut restore: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for entry in versions.iter().rev()
                {
                    ui.horizontal(|ui| {
                        ui.monospace(entry.key.as_str());
                        ui.label(entry.release_version.as_deref().unwrap_or("(version unknown)"));
                        ui.weak(format!("{} files, {}", entry.files, human_bytes(entry.bytes)));
                        ui.weak(entry.reason.as_str());
                        if self.is_busy()
                        {
                            ui.add_enabled(false, egui::Button::new("Restore"));
                        }
                        else if ui
                            .button("Restore")
                            .on_hover_text("Capture the current version, then restore this one")
                            .clicked()
                        {
                            restore = Some(entry.key.clone());
                        }
                    });
                }
            });
        if let Some(key) = restore
        {
            self.request_rollback_mod(id, &key);
        }
    }
}


impl SanAndreasModUi
{

    fn mod_details_conflicts_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(index) = &self.content.index else {
            ui.label("Run Analyze content (left panel) to compute conflicts.");
            return;
        };
        let conflicts: Vec<&ContentEntry> = index
            .entries
            .iter()
            .filter(|entry| entry.is_conflict() && entry.providers.iter().any(|provider| provider == id))
            .collect();
        if conflicts.is_empty()
        {
            ui.label("None of this mod's files conflict with another enabled mod.");
            return;
        }
        // Report the same winner a run would materialize: profile `winners`
        // overrides can beat load order (or suppress every copy).
        let winners = profile_winner_map(&self.game_root(), &self.selected_profile).unwrap_or_default();
        let adapter = discover_install_at(&self.game_root()).map(|install| install.adapter);
        let mut wins = 0usize;
        let mut overwritten = 0usize;
        let mut undecided = 0usize;
        let mut protected = 0usize;
        let mut documentation = 0usize;
        for entry in &conflicts
        {
            if protected_target_kind(adapter, &entry.target).is_some()
            {
                protected += 1;
                continue;
            }
            if is_documentation_target(&entry.target)
            {
                documentation += 1;
                continue;
            }
            let claims = winner_claims(&winners, &entry.target);
            match pick_effective_winner(&entry.providers, &claims)
            {
                None => undecided += 1,
                Some(winner) if winner == id => wins += 1,
                Some(_) => overwritten += 1,
            }
        }
        ui.label(format!(
            "{} conflicting files: {wins} won, {overwritten} overwritten, {undecided} undecided, {protected} protected (never copied), {documentation} documentation-only",
            conflicts.len()
        ));
        if overwritten > 0
        {
            ui.weak(
                "Move this mod later in the load order to win the overwritten files, or use Keep mine to patch the values you want.",
            );
        }
        let win_color = egui::Color32::from_rgb(
            RUNNING_STATUS_RED,
            RUNNING_STATUS_GREEN,
            RUNNING_STATUS_BLUE,
        );
        let lose_color = ui.visuals().warn_fg_color;
        let preview = self
            .mod_info
            .as_ref()
            .and_then(|details| details.conflict_preview.as_ref());
        let take = if let Some((target, differences)) = preview
        {
            Self::mod_details_conflict_preview(ui, target, differences)
        }
        else
        {
            None
        };
        let mut keep: Option<String> = None;
        let mut values: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("mod_info_conflicts")
                    .striped(true)
                    .num_columns(MODLOADER_GRID_COLUMNS + 1)
                    .min_col_width(LOG_PREVIEW_GRID_MIN_COL_WIDTH)
                    .show(ui, |ui| {
                        ui.strong("File");
                        ui.strong("This mod");
                        ui.strong("Winner");
                        ui.strong("");
                        ui.end_row();
                        for entry in &conflicts
                        {
                            let claims = winner_claims(&winners, &entry.target);
                            let winner = pick_effective_winner(&entry.providers, &claims);
                            ui.monospace(&entry.target);
                            let wins = winner.as_deref() == Some(id);
                            let protected = protected_target_kind(adapter, &entry.target).is_some();
                            let documentation = is_documentation_target(&entry.target);
                            if wins
                            {
                                ui.colored_label(win_color, "wins");
                            }
                            else if protected
                            {
                                ui.colored_label(lose_color, "protected");
                            }
                            else if documentation
                            {
                                ui.colored_label(lose_color, "documentation");
                            }
                            else
                            {
                                ui.colored_label(lose_color, "overwritten");
                            }
                            ui.label(
                                winner.clone().unwrap_or_else(|| "none (winner override)".to_string()),
                            );
                            // A win needs no patch; protected and documentation
                            // targets have no functional value to patch.
                            let patching_does_nothing = wins || protected || documentation;
                            if patching_does_nothing
                            {
                                ui.label("");
                            }
                            else
                            {
                                ui.horizontal(|ui| {
                                    let keep_clicked = ui
                                        .small_button("Keep mine")
                                        .on_hover_text(
                                            "Write this mod's differing values as a profile patch that runs after all copies",
                                        )
                                        .clicked();
                                    if keep_clicked
                                    {
                                        keep = Some(entry.target.clone());
                                    }
                                    let values_clicked = ui
                                        .small_button("Values")
                                        .on_hover_text(
                                            "Show the keyed lines this mod sets that the winner overrides",
                                        )
                                        .clicked();
                                    if values_clicked
                                    {
                                        values = Some(entry.target.clone());
                                    }
                                });
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(target) = keep
        {
            self.keep_conflict_values(id, &target);
        }
        if let Some(target) = values
        {
            self.load_conflict_values(id, &target);
        }
        if let Some((target, line_text, section)) = take
        {
            self.keep_conflict_line(&target, &line_text, section.as_deref());
        }
    }
}


impl SanAndreasModUi
{

    /// Inline evidence for one conflicted file: the keyed lines this mod sets
    /// that the winner overrides, capped so a large token table cannot flood
    /// the tab while it stays readable at a glance. Returns the line whose
    /// "Take mine" button was clicked as `(target, line text, section)`.
    fn mod_details_conflict_preview(
        ui: &mut egui::Ui,
        target: &str,
        differences: &[ProviderDifference],
    ) -> Option<(String, String, Option<String>)>
    {
        ui.separator();
        ui.strong(format!("This mod's values in {target}"));
        let mut take: Option<(String, String, Option<String>)> = None;
        let mut shown = 0;
        for difference in differences
        {
            for pair in pair_lines_by_key(&difference.winner_lines, &difference.loser_lines)
            {
                let (Some(winner), Some(loser)) = (&pair.winner, &pair.loser) else {
                    continue;
                };
                if shown == MOD_CONFLICT_PREVIEW_PAIRS
                {
                    ui.weak(format!(
                        "capped at {MOD_CONFLICT_PREVIEW_PAIRS} lines; `conflicts --diff` shows the rest"
                    ));
                    return take;
                }
                let key = key_value_of_line(&loser.text)
                    .map(|(key, _)| key)
                    .unwrap_or_else(|| loser.text.trim().to_string());
                let label = match &loser.section
                {
                    Some(section) => format!("[{section}] {key}"),
                    None => key,
                };
                ui.horizontal(|ui| {
                    let take_clicked = ui
                        .small_button("Take mine")
                        .on_hover_text(
                            "Keep this line's value as a profile patch applied after all copies",
                        )
                        .clicked();
                    if take_clicked
                    {
                        take = Some((
                            target.to_string(),
                            loser.text.clone(),
                            loser.section.clone(),
                        ));
                    }
                    ui.monospace(format!(
                        "override `{label}`: winner L{} {} / mine L{} {}",
                        winner.line, winner.text, loser.line, loser.text
                    ));
                });
                shown += 1;
            }
        }
        if shown == 0
        {
            let identical = !differences.is_empty()
                && differences
                    .iter()
                    .all(|difference| difference.comparison == "identical");
            if identical
            {
                ui.weak(
                    "This mod's copy is byte-identical to the winner — nothing is overridden to keep.",
                );
            }
            else
            {
                ui.weak(
                    "No keyed line differs on both sides for this mod; `conflicts --diff` shows one-sided and comment/ordering differences.",
                );
            }
        }
        return take;
    }
}


impl SanAndreasModUi
{

    fn mod_details_roots_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(item) = self.state.mods.iter().find(|item| item.config.id == id) else {
            ui.label("Mod not found in the library.");
            return;
        };
        ui.monospace(format!("package: {}", item.config.package.display()));
        if let Some(source_root) = &item.config.source_root
        {
            ui.monospace(format!("library: {}", source_root.display()));
        }
        mod_details_option_groups(ui, &item.config.available_options);
        mod_details_readme_order(ui, &item.config.readme_order);
        Self::mod_details_screenshots(ui, item);
        let compose_targets = self
            .mod_info
            .as_ref()
            .map(|details| details.compose_targets.clone())
            .unwrap_or_default();
        Self::mod_details_compose_targets(
            ui,
            &item.config.id,
            &self.selected_profile,
            &compose_targets,
        );
        ui.separator();
        if item.config.install_roots.is_empty()
        {
            ui.label("No install roots detected for this mod.");
            return;
        }
        egui::Grid::new("mod_info_roots")
            .striped(true)
            .num_columns(CONTENT_GRID_COLUMNS)
            .min_col_width(LOG_PREVIEW_GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                ui.strong("Source");
                ui.strong("Target");
                ui.strong("Kind");
                ui.strong("On");
                ui.end_row();
                for root in &item.config.install_roots
                {
                    ui.monospace(&root.source);
                    ui.monospace(&root.target);
                    ui.label(&root.kind);
                    ui.label(if root.enabled { "yes" } else { "no" });
                    ui.end_row();
                }
            });
    }
}


impl SanAndreasModUi
{

    /// External-tool steps: files a run never copies, with the tool that
    /// applies them, an alternative-installer choice group, and the readme
    /// line that names them.
    fn mod_details_steps_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(item) = self.state.mods.iter().find(|item| item.config.id == id) else {
            ui.label("Mod not found in the library.");
            return;
        };
        let payloads = &item.config.manual_payloads;
        if payloads.is_empty()
        {
            ui.label("No external-tool steps for this mod.");
            return;
        }
        ui.weak("Files a run never copies; apply each with the tool it names.");
        let mut load_shared = false;
        if ui
            .button("External-tool writes")
            .on_hover_text(
                "Read the OpenIV manifests for this profile and list every game file this mod's steps declare they write",
            )
            .clicked()
        {
            load_shared = true;
        }
        let choice_color = ui.visuals().warn_fg_color;
        let peers = self
            .mod_info
            .as_ref()
            .map(|details| &details.manual_step_peers);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for payload in payloads
                {
                    ui.monospace(&payload.path);
                    ui.label(format!("{} — {}", payload.tool, payload.reason));
                    let peer_key = payload.path.to_ascii_lowercase();
                    if let Some(providers) = peers.and_then(|peers| peers.get(&peer_key))
                    {
                        let others: Vec<&str> = providers
                            .iter()
                            .map(String::as_str)
                            .filter(|provider| *provider != id)
                            .collect();
                        if !others.is_empty()
                        {
                            ui.colored_label(
                                choice_color,
                                format!(
                                    "shared with {} (apply one)",
                                    others.join(", ")
                                ),
                            );
                        }
                    }
                    if let Some(group) = &payload.choice_group
                    {
                        ui.colored_label(choice_color, format!("choice: {group} (apply one)"));
                    }
                    if let Some(evidence) = &payload.readme_evidence
                    {
                        ui.weak(evidence);
                    }
                    ui.separator();
                }
            });
        if load_shared
        {
            self.load_step_targets(id);
        }
        let mut apply_click: Option<(String, String)> = None;
        let mut clear_click: Option<String> = None;
        let mut suggest_click = false;
        let shared = self
            .mod_info
            .as_ref()
            .and_then(|details| details.step_targets.as_ref());
        if let Some(targets) = shared
        {
            ui.separator();
            if targets.is_empty()
            {
                ui.weak("No external-tool step declares a game file to write.");
                return;
            }
            ui.horizontal(|ui| {
                ui.strong(format!(
                    "{} game file(s) written by this mod's external steps",
                    targets.len()
                ));
                suggest_click = ui
                    .small_button("Use load-order defaults")
                    .on_hover_text(
                        "Record the enabled mod latest in load order (what a file copy would keep) for every undecided shared external-tool target in this profile",
                    )
                    .clicked();
            });
            egui::ScrollArea::vertical()
                .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for target in targets
                    {
                        let others: Vec<&str> = target
                            .providers
                            .iter()
                            .map(String::as_str)
                            .filter(|provider| *provider != id)
                            .collect();
                        let decision = target
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        let also = if others.is_empty()
                        {
                            String::new()
                        }
                        else
                        {
                            format!(" (also: {})", others.join(", "))
                        };
                        ui.monospace(format!("{}{also}{decision}", target.target));
                        let choice = Self::mod_details_step_choice_row(ui, target);
                        let provider = choice.provider;
                        let cleared = choice.cleared;
                        if provider.is_some()
                        {
                            apply_click =
                                provider.map(|provider| (target.target.clone(), provider));
                        }
                        if cleared
                        {
                            clear_click = Some(target.target.clone());
                        }
                    }
                });
        }
        if let Some((target, provider)) = apply_click
        {
            self.choose_step_provider(&target, &provider, id);
        }
        if let Some(target) = clear_click
        {
            self.clear_step_provider(&target, id);
        }
        if suggest_click
        {
            self.suggest_step_defaults(id);
        }
    }
}


impl SanAndreasModUi
{

    /// Provider buttons for one shared target: "apply <mod>" per provider and a
    /// clear button when a decision is recorded. Returns the provider clicked
    /// and whether the decision was cleared.
    fn mod_details_step_choice_row(
        ui: &mut egui::Ui,
        target: &ManualStepTarget,
    ) -> StepChoice
    {
        // Only a target several mods write can have a choice; a
        // single-provider row is information, not a conflict.
        if target.providers.len() < MIN_PROVIDERS
        {
            return StepChoice { provider: None, cleared: false };
        }
        let mut provider_clicked: Option<String> = None;
        let mut clear_clicked = false;
        ui.horizontal(|ui| {
            for provider in &target.providers
            {
                let chosen = target
                    .chosen
                    .as_deref()
                    .map(|current| current.eq_ignore_ascii_case(provider))
                    .unwrap_or(false);
                let label = if chosen { format!("✓ {provider}") } else { format!("apply {provider}") };
                let clicked = ui.small_button(label).clicked();
                if clicked
                {
                    provider_clicked = Some(provider.clone());
                }
            }
            if target.chosen.is_some()
            {
                let clicked = ui.small_button("clear").clicked();
                if clicked
                {
                    clear_clicked = true;
                }
            }
        });
        return StepChoice { provider: provider_clicked, cleared: clear_clicked };
    }
}


impl SanAndreasModUi
{

    /// The mod's content targets in the selected profile: tick any to build a
    /// `compose` command for the selection, or copy a single target's
    /// arguments. The selection is kept in egui memory per mod, so it survives
    /// tab switches without a frame-time recompute.
    fn mod_details_compose_targets(
        ui: &mut egui::Ui,
        mod_id: &str,
        profile: &str,
        targets: &[String],
    )
    {
        if targets.is_empty()
        {
            return;
        }
        ui.separator();
        let memory_id = egui::Id::new(("mod_compose_selection", mod_id));
        let mut selected: BTreeSet<String> = ui
            .data(|data| data.get_temp::<BTreeSet<String>>(memory_id))
            .unwrap_or_default();
        let skip_id = egui::Id::new(("mod_compose_skip", mod_id));
        let mut skip_text: String = ui
            .data(|data| data.get_temp::<String>(skip_id))
            .unwrap_or_default();
        egui::CollapsingHeader::new(format!("Compose assets ({})", targets.len()))
            .id_salt("mod_compose_targets")
            .default_open(false)
            .show(ui, |ui| {
                ui.weak(
                    "Tick targets to copy one `compose` command for the selection,                      or copy a single target's arguments.",
                );
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut skip_text)
                        .hint_text("skip patterns (comma-separated)"),
                );
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for target in targets
                        {
                            ui.horizontal(|ui| {
                                let mut ticked = selected.contains(target);
                                if ui.checkbox(&mut ticked, "").changed()
                                {
                                    if ticked
                                    {
                                        selected.insert(target.clone());
                                    }
                                    else
                                    {
                                        selected.remove(target);
                                    }
                                }
                                if ui.small_button("copy take").clicked()
                                {
                                    ui.ctx().copy_text(format!(
                                        "--take \"{target}\" --from {mod_id}"
                                    ));
                                }
                                ui.monospace(target);
                            });
                        }
                    });
                if selected.is_empty()
                {
                    ui.weak("Select targets to copy a compose command.");
                    return;
                }
                ui.horizontal(|ui| {
                    let chosen: Vec<String> = targets
                        .iter()
                        .filter(|target| selected.contains(*target))
                        .cloned()
                        .collect();
                    let label = format!("Copy compose command ({})", chosen.len());
                    if ui.button(label).clicked()
                    {
                        let skips: Vec<String> = skip_text
                            .split(',')
                            .map(str::trim)
                            .filter(|skip| !skip.is_empty())
                            .map(str::to_string)
                            .collect();
                        let command = compose_command_line(&chosen, mod_id, profile, &skips);
                        ui.ctx().copy_text(command);
                    }
                    if ui.small_button("clear").clicked()
                    {
                        selected.clear();
                    }
                });
            });
        ui.data_mut(|data| data.insert_temp(memory_id, selected));
        ui.data_mut(|data| data.insert_temp(skip_id, skip_text));
    }
}


impl SanAndreasModUi
{

    /// A modinfo screenshot shipped with the package (Fluffy parity). The
    /// viewer is the system image viewer: the manager opens the file instead of
    /// taking on an image-decoding dependency for one preview.
    fn mod_details_screenshots(ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let Some(source_root) = &item.config.source_root else {
            return;
        };
        for metadata in &item.config.package_metadata
        {
            let Some(screenshot) = metadata.screenshot.as_deref() else {
                continue;
            };
            let parent = metadata
                .source
                .rsplit_once('/')
                .map(|(parent, _)| parent)
                .unwrap_or("");
            let path = source_root.join(parent).join(screenshot);
            if !path.is_file()
            {
                continue;
            }
            if ui
                .button("Open screenshot")
                .on_hover_text(path.display().to_string())
                .clicked()
                && let Err(err) = std::process::Command::new("explorer").arg(&path).spawn()
            {
                log_warn!("could not open screenshot {}: {err}", path.display());
            }
        }
    }
}


impl SanAndreasModUi
{

    fn mod_details_readme_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let conflicts = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .map(|item| item.config.readme_conflicts.clone())
            .unwrap_or_default();
        if !conflicts.is_empty()
        {
            ui.strong(format!(
                "Readme-declared incompatibilities ({})",
                conflicts.len()
            ));
            ui.weak(
                "Preflight warns when another enabled mod's name or id matches one of these lines.",
            );
            for conflict in &conflicts
            {
                ui.monospace(&conflict.text).on_hover_text(&conflict.evidence);
            }
            ui.separator();
        }
        let Some(details) = &self.mod_info else {
            return;
        };
        if details.readmes.is_empty()
        {
            ui.label("No readme files found in this mod.");
            return;
        }
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (name, text) in &details.readmes
                {
                    egui::CollapsingHeader::new(name)
                        .id_salt(name)
                        .default_open(details.readmes.len() == 1)
                        .show(ui, |ui| {
                            ui.monospace(text);
                        });
                }
            });
    }
}


impl SanAndreasModUi
{

    /// Editor for a mod's user annotations: color label, categories, and note.
    /// All mutations are deferred until after the widgets render, so `self.mod_meta`
    /// / `self.mod_info` are never borrowed while a setter (which takes `&mut self`)
    /// runs.
    fn mod_details_notes_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let meta = self.mod_meta.get(id).cloned().unwrap_or_default();
        let mut set_color: Option<Option<String>> = None;
        let mut toggle_category: Option<String> = None;
        let mut add_category = false;
        let mut save_note = false;

        ui.horizontal(|ui| {
            ui.label("Color");
            let swatch_size = egui::vec2(MOD_COLOR_SWATCH_WIDTH, MOD_COLOR_SWATCH_HEIGHT);
            for (name, color) in MOD_COLORS
            {
                let selected = meta.color.as_deref() == Some(name);
                let label = if selected { "●" } else { "  " };
                if ui
                    .add(egui::Button::new(label).fill(color).min_size(swatch_size))
                    .on_hover_text(name)
                    .clicked()
                {
                    set_color = Some(Some(name.to_string()));
                }
            }
            if ui.button("none").clicked()
            {
                set_color = Some(None);
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.label("Categories");
            for category in &meta.categories
            {
                if ui
                    .button(format!("{category} ✕"))
                    .on_hover_text("Remove this category")
                    .clicked()
                {
                    toggle_category = Some(category.clone());
                }
            }
            if meta.categories.is_empty()
            {
                ui.weak("none yet");
            }
        });
        ui.horizontal(|ui| {
            if let Some(info) = self.mod_info.as_mut()
            {
                ui.add(
                    egui::TextEdit::singleline(&mut info.new_category)
                        .hint_text("new category")
                        .desired_width(CATEGORY_INPUT_WIDTH),
                );
            }
            if ui.button("Add").clicked()
            {
                add_category = true;
            }
        });

        ui.separator();
        ui.label("Note");
        if let Some(info) = self.mod_info.as_mut()
        {
            ui.add(
                egui::TextEdit::multiline(&mut info.edits.note)
                    .desired_rows(NOTE_EDITOR_ROWS)
                    .desired_width(f32::INFINITY),
            );
        }
        if ui.button("Save note").clicked()
        {
            save_note = true;
        }
        let analysis_notes: Vec<String> = self
            .state
            .mods
            .iter()
            .find(|item| item.config.id == id)
            .map(|item| item.config.notes.clone())
            .unwrap_or_default();
        mod_details_analysis_notes(ui, &analysis_notes);

        if let Some(color) = set_color
        {
            self.set_mod_color(id, color);
        }
        if let Some(category) = toggle_category
        {
            self.toggle_mod_category(ModCategoryToggle { mod_id: id, category: &category });
        }
        if add_category
        {
            let category = self
                .mod_info
                .as_ref()
                .map(|info| info.new_category.trim().to_string())
                .unwrap_or_default();
            if !category.is_empty()
            {
                self.toggle_mod_category(ModCategoryToggle { mod_id: id, category: &category });
                if let Some(info) = self.mod_info.as_mut()
                {
                    info.new_category.clear();
                }
            }
        }
        if save_note
        {
            let note = self
                .mod_info
                .as_ref()
                .map(|info| info.edits.note.clone())
                .unwrap_or_default();
            self.set_mod_note(id, note);
        }
    }
}


impl SanAndreasModUi
{

    pub(super) fn import_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Import Mod");
        ui.label("Review first, then import. Medium-confidence readme matches stay visible for human judgment.");
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button("Discover installed game")
                .on_hover_text(
                    "List detected mod folders, bootstrap files and direct changes without copying",
                )
                .clicked()
            {
                self.refresh_adopt();
            }
            if self.adopt_report.is_some()
            {
                ui.label("Adopt view refreshed");
            }
        });
        if let Some(report) = &self.adopt_report
        {
            ui.collapsing(
                format!("Installed state: {} mod folder(s)", report.candidates.len()),
                |ui| {
                    for candidate in &report.candidates
                    {
                        let matched = candidate
                            .matched_mod
                            .as_deref()
                            .unwrap_or("unmatched");
                        ui.monospace(format!(
                            "{} -> {matched} ({:.0}%) {} files",
                            candidate.folder,
                            candidate.confidence * CONFIDENCE_PERCENT,
                            candidate.files
                        ));
                    }
                    ui.label(format!("Bootstrap entries: {}", report.bootstrap.len()));
                    ui.label(format!("Root ASIs: {}", report.root_asis.len()));
                    ui.label(format!("Direct candidates: {}", report.direct_changes.len()));
                },
            );
            ui.horizontal(|ui| {
                ui.label("Adopt profile name");
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.adopt)
                        .hint_text("adopted"),
                );
                ui.checkbox(&mut self.inputs.adopt_activate, "Activate");
                ui.checkbox(&mut self.inputs.adopt_merge, "Merge")
                    .on_hover_text(
                        "Add missing folders to the named profile instead of requiring a new one \
                         (the CLI's `adopt --merge`)",
                    );
                if ui
                    .button("Adopt as profile")
                    .on_hover_text(
                        "Create a profile from detected mod folders; unmatched folders become local packages that reference the live game folder",
                    )
                    .clicked()
                {
                    self.adopt_installed_state();
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Package or folder");
            let package_editor = egui::TextEdit::singleline(&mut self.inputs.import_path);
            let package_response =
                ui.add_sized([IMPORT_PATH_FIELD_WIDTH, ROW_HEIGHT], package_editor);
            if package_response.changed()
            {
                // Editing the path invalidates proposals from the last review, so
                // "Add to config" can never target a different package.
                self.clear_readme_review();
            }
            if ui
                .button("File…")
                .on_hover_text("Pick a .zip / .wrap / .7z / .rar package")
                .clicked()
            {
                self.browse_package_file();
            }
            if ui
                .button("Folder…")
                .on_hover_text("Pick an already-extracted mod folder")
                .clicked()
            {
                self.browse_package_folder();
            }
        });
        ui.label("Tip: you can also drag a package or your GTA folder onto this window.");
        ui.checkbox(
            &mut self.inputs.deep_inspect,
            "Deep inspect nested archives",
        )
        .on_hover_text("List archives inside the package and report their shapes (bounded by depth and size)");
        ui.horizontal(|ui| {
            ui.label("Password");
            ui.add_sized(
                [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.archive_password)
                    .password(true)
                    .hint_text("encrypted archive (7-Zip backend)"),
            );
            ui.weak("stays in memory only");
        });
        ui.checkbox(
            &mut self.inputs.include_all_options,
            "Include all detected option groups",
        )
        .on_hover_text("Import optional/language/settings folders too; leaves the choice recorded in mod.json");
        let idle = !self.is_busy();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(idle, egui::Button::new("Review package"))
                .on_hover_text("List entries and readmes without writing anything")
                .on_disabled_hover_text("A background task is running")
                .clicked()
            {
                self.analyze_package(ui.ctx());
            }
            if ui
                .add_enabled(idle, egui::Button::new("Import to library"))
                .on_hover_text("Extract the package into the managed library")
                .clicked()
            {
                self.import_package(ui.ctx());
            }
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if self.reviewed_mod_config_path().is_some()
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                && ui
                    .button("Approve review")
                    .on_hover_text(
                        "Set review=approved in this mod's mod.json so a direct/IMG/installer-shaped package can run",
                    )
                    .clicked()
            {
                self.approve_reviewed_mod();
            }
        });
        ui.separator();
        ui.label("Supported: folders, .zip, .wrap, .7z, .rar.");
        if self.summaries.analysis.is_none()
        {
            ui.label("Use Review package to inspect files, readmes, and proposed install roots before committing it to the library.");
        }
        self.readme_proposals_panel(ui);
    }
}


impl SanAndreasModUi
{
    fn readme_proposals_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.separator();
        ui.heading("Readme Review");
        if let Some(summary) = &self.summaries.analysis
        {
            ui.label(summary);
        }
        if self.readme_proposals.is_empty()
        {
            ui.label("No readme proposals yet.");
            return;
        }
        let auto_selected = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::AutoSelected)
            .count();
        let needs_review = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::NeedsReview)
            .count();
        let warnings = self
            .readme_proposals
            .iter()
            .filter(|proposal| proposal.review_state == ReadmeProposalState::WarningOnly)
            .count();
        ui.horizontal_wrapped(|ui| {
            stat_inline(ui, "Auto-selected", auto_selected);
            stat_inline(ui, "Needs review", needs_review);
            stat_inline(ui, "Warnings", warnings);
        });
        // A Copy proposal can only be written into a config that already exists,
        // i.e. after the package has been imported. Surface that state once so
        // each row's button can explain itself instead of failing on click.
        let imported = self
            .reviewed_mod_config_path()
            .map(|path| path.exists())
            .unwrap_or(false);
        if !imported
        {
            ui.label(
                "Import this package to the library to enable applying a proposal to its config.",
            );
        }
        let proposals = self.readme_proposals.to_vec();
        let mut accepted = None;
        egui::ScrollArea::vertical()
            .max_height(DETAILS_PANEL_MAX_HEIGHT)
            .show(ui, |ui| {
                for proposal in &proposals
                {
                    let import_state = if imported {
                        ReadmeImportState::Imported
                    } else {
                        ReadmeImportState::NotImported
                    };
                    if should_show_readme_proposal_panel(ui, proposal, import_state)
                    {
                        accepted = Some(proposal.clone());
                    }
                    ui.add_space(CARD_VERTICAL_GAP);
                }
            });
        if let Some(proposal) = accepted
        {
            self.accept_readme_proposal(&proposal);
        }
    }
}

// folder-organization: coherent: these ordinal files are include! fragments of one module; the flat level is the include order itself, and subfolders would hide that order
/// The run progress bar reserves 140 px.
const PROGRESS_BAR_WIDE: f32 = 140.0;

/// Returns `true` when the user clicked "Add to config" for this proposal.
enum ReadmeImportState
{
    Imported,
    NotImported,
}

impl ReadmeImportState
{
    fn is_imported(self) -> bool
    {
        return matches!(self, Self::Imported);
    }
}

fn should_show_readme_proposal_panel(ui: &mut egui::Ui, proposal: &ReadmeProposal, import_state: ReadmeImportState) -> bool
{
    let mut accepted = false;
    let evidence = format!(
        "{} line {}: {}",
        proposal.source_readme, proposal.line_number, proposal.evidence
    );
    ui.group(|ui| {
        // Header: title, confidence, state — and the action button, so a proposal
        // is one compact row plus its evidence, not a five-line stack.
        ui.horizontal(|ui| {
            ui.strong(readme_proposal_title(proposal));
            ui.weak(format!("{:.0}%", proposal.confidence * PERCENT_SCALE));
            ui.weak(proposal.review_state.to_string());
            if is_readme_proposal_actionable(proposal)
            {
                accepted = ui
                    .add_enabled(import_state.is_imported(), egui::Button::new("Add to config"))
                    .on_hover_text(
                        "Append this copy as an install root on the imported mod's config",
                    )
                    .on_disabled_hover_text("Import this package to the library first")
                    .clicked();
            }
        });
        ui.label(format!("→ {}", proposal.proposed_install));
        let clipped_evidence = clip_text(&evidence, README_EVIDENCE_CLIP);
        ui.small(clipped_evidence).on_hover_text(format!(
            "{evidence}\nNormalized: {}",
            proposal.normalized_text
        ));
        if !proposal.reasons.is_empty()
        {
            ui.small(format!("Why: {}", proposal.reasons.join("; ")));
        }
    });
    return accepted;
}

fn readme_proposal_title(proposal: &ReadmeProposal) -> String
{
    return match proposal.review_state
    {
        ReadmeProposalState::AutoSelected => format!("Ready {}", proposal.action),
        ReadmeProposalState::NeedsReview => format!("Review {}", proposal.action),
        ReadmeProposalState::WarningOnly => format!("Warning {}", proposal.action),
    };
}

/// Only a `copy` proposal with a concrete source and target maps to an install
/// root; relationship hints (requires/conflict/…) are informational only.
fn is_readme_proposal_actionable(proposal: &ReadmeProposal) -> bool
{
    return proposal.action == "copy" && proposal.source.is_some() && proposal.target.is_some();
}

/// One preset difference as a single line: identity plus both values with
/// their source line numbers, `(absent)` where only one side has the setting.
fn preset_difference_label(setting: &PresetDifference) -> String
{
    let value_label = |value: Option<&PresetValueAt>| match value
    {
        Some(value) => format!("{} (L{})", value.value, value.line),
        None => "(absent)".to_string(),
    };
    return format!(
        "{}: base {} / overlay {}",
        setting.identity,
        value_label(setting.base.as_ref()),
        value_label(setting.overlay.as_ref())
    );
}

impl SanAndreasModUi
{

    /// View, compare and edit every ModLoader mod's priority for this profile,
    /// and enable/disable them within ModLoader (priority 0). Edits persist per
    /// profile and are written to modloader.ini via Apply. Requires a content
    /// scan to know which mods are ModLoader mods.
    pub(super) fn modloader_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("ModLoader Priority");
        ui.label(
            "Order and compare ModLoader mods for this profile. Higher priority wins file \
             conflicts; priority 0 disables the mod in ModLoader — its files stay installed and it \
             still shows in the in-game Mod Configuration menu. These override the load-order \
             defaults and are applied automatically when you Play through the manager. Use Apply to \
             also write them into your active ModLoader profile for playing outside the manager.",
        );
        ui.separator();

        let Some(index) = &self.content.index else {
            ui.weak("Run Analyze content (left panel) to list ModLoader mods.");
            return;
        };
        let mut folders: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
        for entry in &index.entries
        {
            if entry.category == ContentCategory::ModLoader
            {
                if let Some(folder) = modloader_folder_of(&entry.target)
                {
                    folders.insert(folder);
                }
            }
        }
        if folders.is_empty()
        {
            ui.label("No ModLoader mods found in this profile's content.");
            return;
        }

        let priorities = self.modloader_priorities.as_ref();
        let mut rows: Vec<(String, i32)> = folders
            .iter()
            .map(|folder| {
                let priority = self
                    .modloader_overrides
                    .iter()
                    .find(|(existing, _)| existing.eq_ignore_ascii_case(folder))
                    .map(|(_, priority)| *priority)
                    .or_else(|| priorities.map(|table| table.for_folder(folder)))
                    .unwrap_or(MODLOADER_DEFAULT_PRIORITY);
                (folder.clone(), priority)
            })
            .collect();
        // Highest priority (runtime winner) first, then by name.
        rows.sort_by(|left, right| right.1.cmp(&left.1).then_with(|| left.0.cmp(&right.0)));

        let mut set_priority: Option<(String, i32)> = None;
        let mut apply = false;
        ui.horizontal(|ui| {
            if ui
                .button("Apply to modloader.ini")
                .on_hover_text("Write these priorities into modloader.ini's active profile")
                .clicked()
            {
                apply = true;
            }
            let overrides = self.modloader_overrides.len();
            if overrides > 0
            {
                ui.weak(format!("{overrides} override(s) set for this profile"));
            }
        });
        ui.separator();

        egui::Grid::new("modloader_priority_grid")
            .striped(true)
            .num_columns(MODLOADER_GRID_COLUMNS)
            .min_col_width(GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                ui.strong("On");
                ui.strong("Priority");
                ui.strong("ModLoader folder");
                ui.end_row();
                for (folder, priority) in &rows
                {
                    let mut enabled = *priority > 0;
                    if ui
                        .checkbox(&mut enabled, "")
                        .on_hover_text(
                            "Enabled in ModLoader — uncheck to set priority 0 (disabled, but still \
                             installed and shown in the in-game menu)",
                        )
                        .changed()
                    {
                        set_priority = Some((
                            folder.clone(),
                            if enabled
                            {
                                MODLOADER_DEFAULT_PRIORITY
                            }
                            else
                            {
                                MODLOADER_MIN_PRIORITY
                            },
                        ));
                    }
                    let mut value = *priority;
                    let response = ui.add_enabled(
                        *priority > 0,
                        egui::DragValue::new(&mut value)
                            .range(MODLOADER_MIN_PRIORITY..=MODLOADER_MAX_PRIORITY)
                            .speed(MODLOADER_PRIORITY_STEP),
                    );
                    if response.changed()
                    {
                        set_priority = Some((
                            folder.clone(),
                            value.clamp(MODLOADER_MIN_PRIORITY, MODLOADER_MAX_PRIORITY),
                        ));
                    }
                    ui.label(folder);
                    ui.end_row();
                }
            });

        if let Some((folder, priority)) = set_priority
        {
            self.set_modloader_priority(&folder, priority);
        }
        if apply
        {
            self.apply_modloader_priorities();
        }
    }
}

impl SanAndreasModUi
{


    pub(super) fn run_panel(&mut self, ui: &mut egui::Ui)
    {
        self.run_panel_environment_section(ui);
        self.run_panel_skipped_files(ui);
        self.run_panel_ignore_files(ui);
        self.run_panel_winners(ui);
        self.run_panel_patches(ui);
        self.run_panel_preset_remix(ui);
        self.run_panel_cleanup_controls(ui);
    }
}

impl SanAndreasModUi
{

    /// Render the isolated-environment status and controls.
    fn run_panel_environment_section(&mut self, ui: &mut egui::Ui)
    {

        self.run_panel_launch_options(ui);
        self.run_panel_vfs(ui);
        ui.collapsing("Environment (isolated build; verify before play)", |ui| {
            let profile = self.selected_profile.clone();
            let build_progress = self
                .environment_progress
                .as_ref()
                .and_then(|slot| slot.lock().ok())
                .and_then(|guard| guard.clone());
            let status = self
                .environment
                .as_ref()
                .filter(|(name, _)| name == &profile)
                .map(|(_, status)| status.clone());
            let built = status.as_ref().map(|status| status.built).unwrap_or(false);
            match status.as_ref().filter(|status| status.built)
            {
                Some(status) => Self::environment_built_panel(ui, status),
                None =>
                {
                    ui.weak(
                        "No environment built for this profile. Build one to play without \
                         writing to the Steam folder.",
                    );
                }
            }
            if let Some(progress) = &build_progress
            {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}: {} / {} file(s)",
                        progress.phase, progress.files_done, progress.files_total
                    ));
                    if progress.files_total > 0
                    {
                        let fraction = (progress.files_done as f32
                            / progress.files_total as f32)
                            .clamp(0.0, 1.0);
                        ui.add(
                            egui::ProgressBar::new(fraction)
                            .desired_width(PROGRESS_BAR_WIDE),
                        );
                    }
                });
            }
            ui.horizontal(|ui| {
                if ui
                    .button(if built { "Rebuild" } else { "Build" })
                    .on_hover_text(
                        "Builds an isolated game root: base files are copied, and large assets \
                         are block-cloned where the volume supports it; no hardlinks",
                    )
                    .clicked()
                {
                    self.build_environment_now(ui.ctx());
                }
                if ui
                    .add_enabled(built, egui::Button::new("Verify"))
                    .on_hover_text("Check the environment against its manifest")
                    .clicked()
                {
                    self.verify_environment_now(ui.ctx());
                }
                let launch = ui
                    .add_enabled(
                        built && self.steam_handoff.is_none(),
                        egui::Button::new("Launch isolated"),
                    )
                    .on_hover_text(
                        "Run the environment's own executable. Hardlinked base assets share \
                         storage with the install, so an in-place write can reach it; use \
                         --copy for a full barrier",
                    );
                if self.steam_play_only(launch).clicked()
                {
                    if !self.try_request_managed_environment_launch(ui.ctx()) && built
                    {
                        self.launch_environment_now();
                    }
                }
                if ui
                    .add_enabled(built, egui::Button::new("Delete"))
                    .on_hover_text("Move the environment to the manager trash")
                    .clicked()
                {
                    self.request_delete_environment();
                }
            });
            if let Some(summary) = &self.summaries.environment_verify
            {
                ui.monospace(summary);
            }
        });
        ui.checkbox(
            &mut self.profile_panel.activate,
            "Activate managed ModLoader profile for this launch",
        )
        .on_hover_text(
            "Writes Profile = SAMM_<profile> into the journaled modloader.ini so a launch that \
             does not pass -modprof still uses this profile's priorities and IgnoreMods.",
        );
        ui.checkbox(
            &mut self.force_preflight,
            "Override preflight blockers for this launch (force)",
        )
        .on_hover_text(
            "Materialize even when package review, compatibility rules, library drift or \
             dependency checks block the run. Each override is recorded in the run journal, \
             matching `prepare-run --force`.",
        );
        let mut check_preflight = false;
        ui.horizontal(|ui| {
            check_preflight = ui
                .button("Check preflight")
                .on_hover_text("Review package shapes and semantic compatibility before launching")
                .clicked();
            if ui
                .button("Preview changes")
                .on_hover_text("Count files, sizes and overwritten destinations without writing")
                .clicked()
            {
                self.preview_run_plan();
            }
        });
        if check_preflight
        {
            self.check_preflight();
        }
        if let Some(summary) = self.summaries.preflight.clone()
        {
            if self.preflight_blocked
            {
                ui.colored_label(ui.visuals().warn_fg_color, summary);
            }
            else
            {
                ui.monospace(summary);
            }
        }
        if let Some(summary) = self.summaries.run_plan.clone()
        {
            ui.monospace(summary);
        }

    }
}

impl SanAndreasModUi
{

    /// Render the per-profile skip_files editor.
    fn run_panel_skipped_files(&mut self, ui: &mut egui::Ui)
    {
        let skip_patterns: Vec<String> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("skip_files"))
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        ui.collapsing("Files skipped in this profile", |ui| {
            let mut remove: Option<String> = None;
            for pattern in &skip_patterns
            {
                ui.horizontal(|ui| {
                    ui.monospace(pattern);
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(pattern.clone());
                    }
                });
            }
            if let Some(pattern) = remove
            {
                self.remove_skip_pattern(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.skip_pattern)
                        .hint_text("script.cs or CLEO/optional/*"),
                );
                if ui.button("Skip file").clicked()
                {
                    self.add_skip_pattern();
                }
            });
        });

    }
}

impl SanAndreasModUi
{

    /// Render the ModLoader IgnoreFiles editor.
    fn run_panel_ignore_files(&mut self, ui: &mut egui::Ui)
    {
        let ignore_patterns: Vec<String> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("ignore_files"))
            .and_then(serde_json::Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(serde_json::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        ui.collapsing("Files hidden from ModLoader (IgnoreFiles)", |ui| {
            let mut remove: Option<String> = None;
            for pattern in &ignore_patterns
            {
                ui.horizontal(|ui| {
                    ui.monospace(pattern);
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(pattern.clone());
                    }
                });
            }
            if let Some(pattern) = remove
            {
                self.remove_ignore_pattern(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.ignore_pattern)
                        .hint_text("weapon.dat or *.dff"),
                );
                if ui.button("Ignore file").clicked()
                {
                    self.add_ignore_pattern();
                }
            });
        });

    }
}

impl SanAndreasModUi
{

    /// Render the per-file winner editor.
    fn run_panel_winners(&mut self, ui: &mut egui::Ui)
    {
        let winners: Vec<(String, String)> = self
            .state
            .selected_profile
            .as_ref()
            .and_then(|profile| profile.extra.get("winners"))
            .and_then(serde_json::Value::as_object)
            .map(|object| {
                object
                    .iter()
                    .filter_map(|(pattern, winner)| {
                        winner.as_str().map(|winner| (pattern.clone(), winner.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default();
        ui.collapsing("Per-file winners", |ui| {
            let enabled_ids: BTreeSet<String> = self
                .state
                .selected_profile
                .as_ref()
                .map(|profile| {
                    profile
                        .mods
                        .iter()
                        .filter(|entry| entry.enabled)
                        .map(|entry| entry.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            let mut remove: Option<String> = None;
            for (pattern, winner) in &winners
            {
                ui.horizontal(|ui| {
                    ui.monospace(format!("{pattern} = {winner}"));
                    if !enabled_ids.iter().any(|id| id.eq_ignore_ascii_case(winner))
                    {
                        ui.colored_label(ui.visuals().warn_fg_color, "not enabled")
                            .on_hover_text(
                                "No enabled mod by this id copies the file, so preflight blocks \
                                 the run until the winner is enabled or cleared.",
                            );
                    }
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(pattern.clone());
                    }
                });
            }
            if let Some(pattern) = remove
            {
                self.remove_file_winner(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.winner_pattern)
                        .hint_text("modloader/Mod/file.dat"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.winner_mod)
                        .hint_text("mod-id"),
                );
                if ui.button("Set winner").clicked()
                {
                    self.add_file_winner();
                }
            });
        });

    }
}

impl SanAndreasModUi
{

    /// Render the profile patch editor.
    fn run_panel_patches(&mut self, ui: &mut egui::Ui)
    {
        let patches = list_profile_patches(&self.game_root(), &self.selected_profile)
            .unwrap_or_default();
        ui.collapsing("Profile patches (applied after copies)", |ui| {
            let mut remove: Option<String> = None;
            for (target, operations) in &patches
            {
                let count = operations.as_array().map(Vec::len).unwrap_or(0);
                ui.horizontal(|ui| {
                    ui.monospace(format!("{target} ({count} op(s))"));
                    if ui.small_button("remove").clicked()
                    {
                        remove = Some(target.clone());
                    }
                });
            }
            if let Some(target) = remove
            {
                self.remove_profile_patches_for_target(&target);
            }
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("patch-operation")
                    .selected_text(&self.inputs.patch.operation)
                    .show_ui(ui, |ui| {
                        for operation in PATCH_OPERATIONS
                        {
                            ui.selectable_value(
                                &mut self.inputs.patch.operation,
                                operation.to_string(),
                                operation,
                            );
                        }
                    });
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.target)
                        .hint_text("data/settings.ini"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.match_text)
                        .hint_text("match text"),
                );
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.line)
                        .hint_text("replacement line"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.key).hint_text("key"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.value).hint_text("value"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.patch.section)
                        .hint_text("[section]"),
                );
            });
            if ui
                .button("Add patch")
                .on_hover_text(
                    "set/remove-key understand key=value, key: value and token tables; \
                     section scopes INI keys",
                )
                .clicked()
            {
                self.add_profile_patch_from_inputs();
            }
        });

    }
}

impl SanAndreasModUi
{

    /// Render the preset remix panel and apply a taken setting.
    fn run_panel_preset_remix(&mut self, ui: &mut egui::Ui)
    {
        let mut take_setting: Option<String> = None;
        ui.collapsing("Preset remix (settings from a losing provider)", |ui| {
            ui.weak(
                "Take chosen key=value settings from a losing provider's copy; they run                  as patches after the winner is written.",
            );
            ui.horizontal(|ui| {
                if ui
                    .button("Find configs")
                    .on_hover_text(
                        "List the profile's key=value configs (ReShade/ENB presets, ini/cfg) with setting counts",
                    )
                    .clicked()
                {
                    self.load_profile_configs();
                }
                if let Some(configs) = self.profile_panel.configs.as_ref()
                {
                    ui.weak(format!("{} config(s) listed", configs.len()));
                }
            });
            if let Some(configs) = self.profile_panel.configs.as_ref()
            {
                let rows: Vec<(String, String, usize)> = configs
                    .iter()
                    .map(|config| {
                        (
                            config.target.clone(),
                            config.providers.join(", "),
                            config.settings,
                        )
                    })
                    .collect();
                egui::ScrollArea::vertical()
                    .id_salt("preset_config_list")
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (target, providers, settings) in rows
                        {
                            ui.horizontal(|ui| {
                                if ui.small_button("use").clicked()
                                {
                                    self.inputs.preset.target = target.clone();
                                }
                                ui.monospace(format!(
                                    "{target} [{providers}] {settings} setting(s)"
                                ));
                            });
                        }
                    });
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.target)
                        .hint_text("game-relative config"),
                );
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.from)
                        .hint_text("losing mod-id"),
                );
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.only)
                        .hint_text("only: Section/Key, Key, Section/* (comma-separated)"),
                );
                if ui.button("Preview differences").clicked()
                {
                    self.preview_preset_difference();
                }
                if ui
                    .button("Mix into patches")
                    .on_hover_text(
                        "Record the chosen settings from the losing provider as profile patches",
                    )
                    .clicked()
                {
                    self.mix_preset_from_inputs();
                }
            });
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.preset.plan)
                        .hint_text("recipe file (preset mix-plan JSON)"),
                );
                if ui
                    .button("Apply recipe")
                    .on_hover_text(
                        "Record every pick's settings from the recipe, in order (later picks win)",
                    )
                    .clicked()
                {
                    self.mix_preset_from_recipe();
                }
            });
            if let Some(difference) = self.preset_diff.as_ref()
            {
                ui.separator();
                ui.monospace(format!(
                    "{}: winner {} / overlay {} ({} differing)",
                    difference.target,
                    difference.base_mod,
                    difference.overlay_mod,
                    difference.differences.len()
                ));
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for setting in &difference.differences
                        {
                            ui.horizontal(|ui| {
                                if ui.small_button("Take").clicked()
                                {
                                    take_setting = Some(setting.identity.clone());
                                }
                                ui.monospace(preset_difference_label(setting));
                            });
                        }
                    });
            }
        });
        if let Some(identity) = take_setting
        {
            self.take_preset_setting(&identity);
        }

    }
}

impl SanAndreasModUi
{

    /// Render the pending-run cleanup summary and controls.
    fn run_panel_cleanup_controls(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            if ui
                .button("Clean selected")
                .on_hover_text("Delete the selected run's materialized files (asks first)")
                .clicked()
            {
                self.request_cleanup_selected();
            }
            if ui.button("Check status").clicked()
            {
                self.refresh_pending_runs();
            }
            if ui
                .button("Clean finished")
                .on_hover_text("Delete all finished runs' materialized files (asks first)")
                .clicked()
            {
                self.request_cleanup_finished();
            }
        });
        self.executables_editor(ui);
        ui.separator();
        self.overwrite_panel(ui);
        ui.separator();
        ui.heading("Temporary Files Cleanup");
        if self.pending_runs.is_empty()
        {
            ui.label("No temporary mod files are waiting for cleanup.");
        }
        else
        {
            let stale = count_pending_status(self, PendingRunStatus::Stale);
            let running = count_pending_status(self, PendingRunStatus::Running);
            let unknown = count_pending_status(self, PendingRunStatus::Unknown);
            let invalid = count_pending_status(self, PendingRunStatus::Invalid);
            ui.horizontal_wrapped(|ui| {
                summary_tile(ui, SummaryTile { label: "Finished", value: &stale.to_string() });
                summary_tile(ui, SummaryTile { label: "Running", value: &running.to_string() });
                summary_tile(ui, SummaryTile { label: "Unknown", value: &unknown.to_string() });
                summary_tile(ui, SummaryTile { label: "Invalid", value: &invalid.to_string() });
            });
            ui.label("Running games block cleanup. Finished runs can be cleaned safely from here.");
            let pending_runs = self.pending_runs.to_vec();
            egui::Grid::new("pending_run_grid")
                .striped(true)
                .min_col_width(PENDING_RUN_GRID_MIN_COL_WIDTH)
                .show(ui, |ui| {
                    ui.label("Status");
                    ui.label("PID");
                    ui.label("Detail");
                    ui.label("Cleanup record");
                    ui.label("");
                    ui.end_row();
                    for record in pending_runs
                    {
                        ui.monospace(record.status.to_string());
                        let pid = record
                            .pid
                            .map(|pid| pid.to_string())
                            .unwrap_or_else(|| "unknown".to_string());
                        ui.monospace(pid);
                        ui.label(&record.detail);
                        ui.monospace(record.journal.display().to_string());
                        if ui
                            .button("Clean")
                            .on_hover_text("Delete this run's materialized files (asks first)")
                            .clicked()
                        {
                            self.request_cleanup_record(record);
                        }
                        ui.end_row();
                    }
                });
        }
        ui.separator();
        ui.heading("Game Infrastructure");
        infrastructure_grid(ui, &self.state.infrastructure);

    }
}


impl SanAndreasModUi
{

    fn run_panel_launch_options(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Play Selected Profile");
        ui.separator();
        let active_count = selected_profile_entries(&self.state, &self.selected_profile)
            .iter()
            .filter(|entry| entry.enabled)
            .count();
        let profile_title = self.profile_label(&self.selected_profile);
        ui.horizontal_wrapped(|ui| {
            summary_tile(ui, SummaryTile { label: "Profile", value: &profile_title });
            summary_tile(ui, SummaryTile { label: "Enabled mods", value: &active_count.to_string() });
            summary_tile(ui, SummaryTile { label: "Cleanup", value: if self.pending_runs.is_empty() { "clear" } else { "needed" } });
            summary_tile(ui, SummaryTile { label: "Readiness", value: readiness_label(self) });
        });
        ui.label(
            "The run target (play the profile or a tool) lives in the top toolbar. This tab \
             configures tools and cleans up the temporary files left after a run.",
        );
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Deployment");
            let mut mode = self.deployment_mode();
            let previous = mode;
            egui::ComboBox::from_id_salt("deployment_mode")
                .selected_text(mode.label())
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Native,
                        DeploymentMode::Native.label(),
                    );
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Environment,
                        DeploymentMode::Environment.label(),
                    );
                    ui.selectable_value(
                        &mut mode,
                        DeploymentMode::Vfs,
                        DeploymentMode::Vfs.label(),
                    );
                });
            if mode != previous
            {
                self.set_deployment_mode(mode);
            }
            ui.weak(
                "Isolated launches build the environment first when it is missing",
            );
        });
        ui.horizontal(|ui| {
            ui.label("Saves");
            let names: Vec<String> =
                self.save_panel.sets.iter().map(|set| set.name.clone()).collect();
            let current = match &self.save_panel.launch
            {
                LaunchSaveSet::Default => "Default vault".to_string(),
                LaunchSaveSet::Shared => "Shared (unmanaged)".to_string(),
                LaunchSaveSet::Named(name) => name.clone(),
            };
            egui::ComboBox::from_id_salt("launch_save_set")
                .selected_text(current)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            matches!(&self.save_panel.launch, LaunchSaveSet::Default),
                            "Default vault (first use prompts)",
                        )
                        .clicked()
                    {
                        self.save_panel.launch = LaunchSaveSet::Default;
                    }
                    if ui
                        .selectable_label(
                            matches!(&self.save_panel.launch, LaunchSaveSet::Shared),
                            "Shared (no managed saves)",
                        )
                        .clicked()
                    {
                        self.save_panel.launch = LaunchSaveSet::Shared;
                    }
                    for name in names
                    {
                        let selected = matches!(
                            &self.save_panel.launch,
                            LaunchSaveSet::Named(current) if current == &name
                        );
                        if ui.selectable_label(selected, &name).clicked()
                        {
                            self.save_panel.launch = LaunchSaveSet::Named(name.clone());
                        }
                    }
                });
            ui.weak(
                "For the next environment, VFS or native launch; native Play is shared \
                 unless a set is selected",
            );
        });
        let mut allow_cloud = self.allow_cloud;
        if ui
            .checkbox(
                &mut allow_cloud,
                "Allow a cloud-synced save root for managed launches",
            )
            .on_hover_text(
                "OneDrive and similar clients can race the managed save session. Enable this only \
                 after pausing sync or accepting the risk. The choice is saved for the Steam \
                 launch prompt too.",
            )
            .changed()
        {
            self.allow_cloud = allow_cloud;
            self.set_allow_cloud_saves(allow_cloud);
        }
    }
}


impl SanAndreasModUi
{

    fn environment_built_panel(ui: &mut egui::Ui, status: &CowStatus)
    {

            ui.label(format!("Built at {}", status.environment_root));
            if let Some(manifest) = &status.manifest
            {
                ui.weak(format!(
                    "{} base files ({} linked, {} copied), {} overlay files, {}",
                    manifest.stats.base.files,
                    manifest.stats.base.linked,
                    manifest.stats.base.copied,
                    manifest.stats.overlay_files,
                    human_bytes(manifest.stats.copied_bytes)
                ));
                if !manifest.recipe_sha256.is_empty()
                {
                    ui.weak(format!("recipe: {}", manifest.recipe_sha256));
                }
                if let Some(version) = manifest.game_version.as_deref()
                {
                    ui.weak(format!("game version: {version}"));
                }
            }
            ui.weak(if status.write_isolated
            {
                "Write isolation: no base file is hardlinked; each is copied or \
                 block-cloned, so an in-place write cannot reach the install."
            }
            else
            {
                "Write isolation: partial — this environment was built with --hardlink \
                 (shared storage); an in-place write can reach the base install. Rebuild \
                 without --hardlink for a full barrier."
            });
            if status.stale
            {
                ui.colored_label(
                    ui.visuals().warn_fg_color,
                    if status.game_version_changed
                    {
                        "The installed game version changed since this environment was \
                         built; rebuild before launching."
                    }
                    else
                    {
                        "The profile changed since this environment was built; rebuild \
                         before launching."
                    },
                );
            }
            ui.weak(
                "Launch verifies every file first; a tampered tree is refused so the \
                 base install cannot be written accidentally.",
            );
    }
}


impl SanAndreasModUi
{

    fn run_panel_vfs(&mut self, ui: &mut egui::Ui)
    {
        let provider = vfs_provider_status();
        ui.collapsing("Virtual filesystem (USVFS provider)", |ui| {
            ui.weak(format!(
                "provider: available={} mount={} launch={} write_isolation={}",
                provider.available,
                provider.mount_supported,
                provider.launch_supported,
                provider.write_isolation_supported
            ));
            if let Some(reason) = &provider.reason
            {
                ui.weak(reason);
            }
            let isolation = provider.write_isolation_supported;
            if !isolation
            {
                ui.checkbox(
                    &mut self.vfs_accept_writes,
                    "I understand existing base and mod-source files can be written",
                );
                ui.weak(
                    "The provider redirects new files to a manager-owned overwrite \
                     directory, but in-place writes to existing files are not isolated. \
                     Mounted library sources are verified and reported as drift after the \
                     run; use an isolated environment when write isolation is required.",
                );
            }
            let writable = isolation || self.vfs_accept_writes;
            // A window the Steam prompt opened launches only through its Play.
            let launchable_here = writable && self.steam_handoff.is_none();
            // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            let launch = ui
                .add_enabled(
                    provider.available
                        && provider.mount_supported
                        && provider.launch_supported
                        && launchable_here,
                    egui::Button::new("Launch through VFS"),
                )
                .on_hover_text(
                    "Mount the profile's overlay plan and launch the game through the \
                     provider; waits for the game to exit",
                );
            if self.steam_play_only(launch).clicked()
            {
                self.start_vfs_launch(ui.ctx());
            }
            ui.weak("Experimental; verify the game and logs before relying on it.");
        });
    }

    /// Explain a launch button that a window the Steam prompt opened disables:
    /// a game started from this window keeps Steam's session open after it.
    fn steam_play_only(&self, response: egui::Response) -> egui::Response
    {
        if self.steam_handoff.is_none()
        {
            return response;
        }
        return response.on_disabled_hover_text(
            "Opened from Steam: use Play through Steam, so Steam's session ends when the game does",
        );
    }
}


impl SanAndreasModUi
{

    /// Manage external run targets (MO2's executables): list the configured
    /// tools with a Remove button, and a form to add a new one.
    fn executables_editor(&mut self, ui: &mut egui::Ui)
    {
        egui::CollapsingHeader::new("Run targets / tools")
            .id_salt("executables_editor")
            .show(ui, |ui| {
                ui.label(
                    "Configure external tools (map editors, IMG tools, a CLEO debugger, or the \
                     game with custom args) to launch from the dropdown above.",
                );
                if self.executables.is_empty()
                {
                    ui.weak("No tools configured yet.");
                }
                else
                {
                    let mut remove_index = None;
                    for (index, tool) in self.executables.iter().enumerate()
                    {
                        ui.horizontal(|ui| {
                            ui.strong(&tool.name);
                            ui.monospace(&tool.path);
                            if !tool.args.is_empty()
                            {
                                ui.weak(format!("args: {}", tool.args));
                            }
                            if ui.button("Remove").clicked()
                            {
                                remove_index = Some(index);
                            }
                        });
                    }
                    if let Some(index) = remove_index
                    {
                        self.remove_executable(index);
                    }
                }
                ui.separator();
                ui.label("Add a tool");
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.add_sized(
                        [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_name),
                    );
                    ui.label("Args");
                    ui.add_sized(
                        [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_args)
                            .hint_text("-optional -flags"),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("Path");
                    ui.add_sized(
                        [TOOL_PATH_FIELD_WIDTH, ROW_HEIGHT],
                        egui::TextEdit::singleline(&mut self.new_tool_path)
                            .hint_text("full path to a .exe"),
                    );
                    if ui.button("Browse…").clicked()
                    {
                        self.browse_tool_path();
                    }
                    if ui.button("Add").clicked()
                    {
                        self.add_executable();
                    }
                });
            });
    }
}


impl SanAndreasModUi
{

    /// MO2's "overwrite": game-folder files under mod areas that no enabled mod
    /// provides — installed by hand or left by a tool. Computed on the last
    /// content scan; the manager never touches these, so they persist across runs.
    fn overwrite_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Unmanaged Files (Overwrite)");
        if self.content.index.is_none()
        {
            ui.weak("Run Analyze content (left panel) to detect unmanaged files.");
            return;
        }
        if self.overwrite_files.is_empty()
        {
            ui.label(
                "No unmanaged files under modloader/ or cleo/ — everything there is provided by an \
                 enabled mod or is loader infrastructure.",
            );
            return;
        }
        ui.label(format!(
            "{} file(s) under modloader/ or cleo/ that no enabled mod in this profile provides. \
             Installed manually or left by a tool — the manager does not touch them.",
            self.overwrite_files.len()
        ));
        egui::ScrollArea::vertical()
            .id_salt("overwrite_files")
            .auto_shrink([false, true])
            .max_height(OVERWRITE_PANEL_MAX_HEIGHT)
            .show(ui, |ui| {
                for file in self
                    .overwrite_files
                    .iter()
                    .take(OVERWRITE_VISIBLE_FILE_LIMIT)
                {
                    ui.monospace(file);
                }
                if self.overwrite_files.len() > OVERWRITE_VISIBLE_FILE_LIMIT
                {
                    ui.weak(format!(
                        "{} more not shown",
                        self.overwrite_files.len() - OVERWRITE_VISIBLE_FILE_LIMIT
                    ));
                }
            });
    }
}


impl SanAndreasModUi
{
    pub(super) fn telemetry_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Telemetry");
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            stat_inline(ui, "Imports", self.telemetry.imports);
            stat_inline(ui, "Runs", self.telemetry.run_journals);
            stat_inline(ui, "Failed", self.telemetry.failed_launches);
            stat_inline(ui, "Installs", self.telemetry.install_journals);
            stat_inline(ui, "Copied", self.telemetry.copied_files);
            stat_inline(ui, "Overwrites", self.telemetry.overwritten_files);
            stat_inline(ui, "Cleanup", self.telemetry.pending_cleanup);
            stat_inline(ui, "New files", self.telemetry.new_files);
            stat_inline(ui, "Blocked bootstrap", self.telemetry.blocked_bootstrap);
            stat_inline(ui, "Missing sources", self.telemetry.missing_sources);
            stat_inline(ui, "Journals", self.telemetry.journals);
        });
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Filter");
            ui.add_sized(
                [TELEMETRY_FILTER_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.telemetry_search),
            );
            egui::ComboBox::from_id_salt("filters.telemetry_kind")
                .selected_text(&self.filters.telemetry_kind)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.filters.telemetry_kind, "all".to_string(), "all");
                    ui.selectable_value(
                        &mut self.filters.telemetry_kind,
                        "import".to_string(),
                        "imports",
                    );
                    ui.selectable_value(&mut self.filters.telemetry_kind, "run".to_string(), "runs");
                    ui.selectable_value(
                        &mut self.filters.telemetry_kind,
                        "install".to_string(),
                        "installs",
                    );
                });
            if ui.button("Export JSON").clicked()
            {
                self.export_telemetry();
            }
            if ui
                .button("Export state report…")
                .on_hover_text(
                    "Write `report state` (profile, mods, preflight, conflicts, dependencies, \
                     baseline, trash) as Markdown or JSON",
                )
                .clicked()
            {
                self.export_state_report();
            }
        });
        ui.separator();
        ui.heading("Recent Activity");
        let recent_events = filtered_telemetry_events(TelemetryEventFilter { events: &self.telemetry.recent_events, search: &self.telemetry_search, kind_filter: &self.filters.telemetry_kind });
        if recent_events.is_empty()
        {
            ui.label("No telemetry records yet.");
        }
        else
        {
            egui::Grid::new("telemetry_recent_events")
                .striped(true)
                .min_col_width(TELEMETRY_GRID_MIN_COL_WIDTH)
                .show(ui, |ui| {
                    ui.strong("Type");
                    ui.strong("When");
                    ui.strong("Name");
                    ui.strong("Details");
                    ui.end_row();
                    for event in recent_events
                        .into_iter()
                        .take(TELEMETRY_VISIBLE_EVENT_LIMIT)
                    {
                        ui.label(&event.kind);
                        ui.monospace(human_datetime(event.created_unix))
                            .on_hover_text(format!("unix {}", event.created_unix));
                        let clipped_title = clip_text(&event.title, TELEMETRY_TITLE_CLIP);
                        ui.label(clipped_title).on_hover_text(&event.title);
                        let clipped_detail = clip_text(&event.detail, TELEMETRY_DETAIL_CLIP);
                        ui.label(clipped_detail).on_hover_text(&event.detail);
                        ui.end_row();
                    }
                });
        }
        ui.separator();
        ui.heading("Per-Mod History");
        let mod_rows = filtered_mod_history(&self.telemetry.mod_history, &self.telemetry_search);
        if mod_rows.is_empty()
        {
            ui.label("No per-mod telemetry yet.");
            return;
        }
        egui::Grid::new("telemetry_mod_history")
            .striped(true)
            .min_col_width(TELEMETRY_GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                ui.strong("Mod");
                ui.strong("Imports");
                ui.strong("Runs");
                ui.strong("Installs");
                ui.strong("Copied");
                ui.strong("Overwrites");
                ui.strong("Issues");
                ui.strong("Last seen");
                ui.end_row();
                for row in mod_rows.into_iter().take(TELEMETRY_VISIBLE_EVENT_LIMIT)
                {
                    ui.label(&row.id);
                    ui.monospace(row.imports.to_string());
                    ui.monospace(row.runs.to_string());
                    ui.monospace(row.installs.to_string());
                    ui.monospace(row.copied_files.to_string());
                    ui.monospace(row.overwritten_files.to_string());
                    ui.monospace((row.missing_sources + row.blocked_bootstrap).to_string());
                    ui.monospace(human_datetime(row.last_seen_unix))
                        .on_hover_text(format!("unix {}", row.last_seen_unix));
                    ui.end_row();
                }
            });
    }
}

struct TelemetryEventFilter<'a>
{
    events: &'a [TelemetryEvent],
    search: &'a str,
    kind_filter: &'a str,
}

fn filtered_telemetry_events(filter: TelemetryEventFilter<'_>) -> Vec<TelemetryEvent>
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

fn filtered_mod_history(rows: &[ModTelemetry], search: &str) -> Vec<ModTelemetry>
{
    let needle = search.trim().to_ascii_lowercase();
    return rows.iter()
        .filter(|row| needle.is_empty() || row.id.to_ascii_lowercase().contains(&needle))
        .cloned()
        .collect();
}
/// Fixed field widths and list bounds for the Health page.
const MAX_KEPT_VERSIONS: usize = 50;
const HEALTH_LIST_LIMIT: usize = 20;
const SESSION_LIST_LIMIT: usize = 8;
/// One week, in minutes.
const MAX_UPDATE_INTERVAL_MINUTES: u64 = 7 * 24 * 60;

/// Trash batches listed in the Health tab before the list is truncated.
const TRASH_VISIBLE_BATCHES: usize = 20;

impl SanAndreasModUi
{

    /// The Health tab: the same findings as `doctor`, with explicit refresh so no
    /// disk work happens on every frame.
    pub(super) fn health_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            ui.heading("Health");
            if ui.button("Refresh").clicked()
            {
                self.refresh_doctor();
            }
            ui.checkbox(&mut self.doctor_show_suppressed, "Show suppressed");
        });
        ui.horizontal(|ui| {
            if ui.button("Verify bootstrap").clicked()
            {
                self.refresh_bootstrap();
            }
            if ui
                .button("Collect old runs")
                .on_hover_text("Prune old journals/backups into restorable trash")
                .clicked()
            {
                self.collect_old_runs();
            }
            if ui
                .button("Prune ModLoader profiles")
                .on_hover_text("Journaled removal of stale [Profiles.SAMM_*] sections")
                .clicked()
            {
                self.request_prune_modloader();
            }
            if ui
                .button("Apply safe fixes")
                .on_hover_text(
                    "Like `doctor --fix`: prune stale ModLoader profiles and apply catalog fixes \
                     (IgnoreFiles + priorities) to the active profile. Journaled; never deletes \
                     mod files.",
                )
                .clicked()
            {
                self.apply_doctor_fixes();
            }
            let interrupted_install = self
                .doctor
                .as_ref()
                .map(|report| {
                    report
                        .findings
                        .iter()
                        .any(|finding| finding.id == "install.interrupted")
                })
                .unwrap_or(false);
            if interrupted_install
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                && ui
                    .button("Recover interrupted install")
                    .on_hover_text(
                        "Roll back the crashed install from its journal and clear the install lock",
                    )
                    .clicked()
            {
                self.request_recover_install();
            }
            if ui.button("Create baseline").clicked()
            {
                self.create_baseline_now();
            }
            if ui.button("Check baseline").clicked()
            {
                self.check_baseline_now();
            }
            if let Some(summary) = self.summaries.baseline.clone()
            {
                ui.monospace(summary);
            }
            if let Some(report) = &self.bootstrap_report
            {
                ui.label(format!(
                    "bootstrap: {} required error(s), {} optional warning(s)",
                    report.errors, report.warnings
                ));
            }
            if ui
                .button("Export experiment record")
                .on_hover_text(
                    "Write a portable record of this profile's identity, environment recipe, \
                     bound save revision and mod source hashes, with a digest",
                )
                .clicked()
            {
                self.export_experiment_record();
            }
            if ui
                .button("Verify experiment record")
                .on_hover_text(
                    "Compare a saved record with the environment currently on disk",
                )
                .clicked()
            {
                self.verify_experiment_record_from_ui();
            }
            if ui
                .button("Inspect save file…")
                .on_hover_text(
                    "Read-only GTA SA save metadata: checksum, name, money, missions",
                )
                .clicked()
            {
                self.inspect_save_file_from_ui();
            }
            if ui
                .button("Inspect IMG archive…")
                .on_hover_text(
                    "Read-only GTA SA VER2 IMG directory: entry count, sizes, bounds",
                )
                .clicked()
            {
                self.inspect_img_from_ui();
            }
        });
        self.health_save_sets_panel(ui);
        ui.collapsing("Completion gate", |ui| {
            if ui
                .button("Measure gate")
                .on_hover_text(
                    "Measure the review's completion rungs for the selected profile \
                     (same as `report gate`)",
                )
                .clicked()
            {
                self.refresh_completion_gate();
            }
            let report = self.completion_gate.clone();
            let Some(report) = report
            else
            {
                ui.weak("Not measured for this profile yet.");
                return;
            };
            ui.weak(format!(
                "{} ok, {} attention, {} blocked, {} manual, {} unknown",
                report.summary.ok,
                report.summary.attention,
                report.summary.blocked,
                report.summary.manual,
                report.summary.unknown
            ));
            if report.profile != self.selected_profile
            {
                ui.weak(format!(
                    "Measured for {}; measure again for the selected profile.",
                    report.profile
                ));
                return;
            }
            for item in &report.items
            {
                let warn = matches!(item.status.label(), "attention" | "blocked");
                let text = format!("[{}] {}: {}", item.status.label(), item.id, item.detail);
                if warn
                {
                    ui.colored_label(ui.visuals().warn_fg_color, text);
                }
                else
                {
                    ui.label(text);
                }
            }
        });
        ui.collapsing("Development links", |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.inputs.dev_link_target)
                        .hint_text("target, e.g. modloader/MyMod")
                        .desired_width(WIDE_FIELD_WIDTH),
                );
                if ui
                    .button("Link folder…")
                    .on_hover_text(
                        "Register a working folder as an in-place package in this profile; edits \
                         are copied on the next run",
                    )
                    .clicked()
                {
                    self.link_dev_folder_from_ui();
                }
            });
            let profile = self.selected_profile.clone();
            let packages =
                collect_local_packages(&self.game_root(), &profile).unwrap_or_default();
            if packages.is_empty()
            {
                ui.weak("No in-place/dev packages for this profile.");
            }
            for package in &packages
            {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} [{}] {} → {}",
                        package.id,
                        package.kind,
                        package.source,
                        package.target.as_deref().unwrap_or("(live folder)")
                    ));
                    if ui
                        .small_button("Refresh baseline")
                        .on_hover_text(
                            "Re-record this folder's counts/fingerprints after a deploy",
                        )
                        .clicked()
                    {
                        self.refresh_dev_package_now(&package.id);
                    }
                    if ui
                        .small_button("Unlink")
                        .on_hover_text(
                            "Remove from every profile; package/config go to trash, source is kept",
                        )
                        .clicked()
                    {
                        self.request_unlink_dev_package(&package.id);
                    }
                });
                if let Some(drift) = &package.drift
                {
                    let total = drift.changed.len() + drift.added.len() + drift.removed.len();
                    ui.weak(if total == 0
                    {
                        "files unchanged since link".to_string()
                    }
                    else
                    {
                        format!(
                            "drift: {} changed, {} added, {} removed",
                            drift.changed.len(),
                            drift.added.len(),
                            drift.removed.len()
                        )
                    });
                }
            }
        });
        self.health_update_status_panel(ui);
        ui.collapsing("Update retention", |ui| {
            ui.horizontal(|ui| {
                ui.label("Keep versions per mod");
                ui.add(egui::DragValue::new(&mut self.update.keep_versions).range(0..=MAX_KEPT_VERSIONS));
                if ui
                    .button("Check")
                    .on_hover_text("Report what would be pruned; writes nothing")
                    .clicked()
                {
                    self.prune_updates(true);
                }
                if ui
                    .button("Prune to trash")
                    .on_hover_text(
                        "Move older captured versions and update plans/batches to the manager trash",
                    )
                    .clicked()
                {
                    self.prune_updates(false);
                }
            });
            ui.weak(
                "Pruning is reversible with `trash restore`; the current version of each mod is \
                 always kept.",
            );
        });
        if let Some(report) = &self.bootstrap_report
        {
            ui.collapsing("Bootstrap components", |ui| {
                for check in &report.checks
                {
                    let status = if check.ok {
                        "ok"
                    } else if check.required {
                        "MISSING"
                    } else {
                        "warn"
                    };
                    ui.monospace(format!("[{status}] {}: {}", check.label, check.detail));
                }
            });
        }
        // Body runs only while the section is open, so the catalog check is not
        // repeated every frame.
        ui.collapsing("Dependencies (SA catalog)", |ui| {
            self.dependency_catalog_panel(ui);
        });
        ui.collapsing("Trash", |ui| {
            if !self.trash_checked
            {
                self.refresh_trash();
            }
            ui.label(
                "Removed mods, old journals/backups and stale ModLoader sections move to a \
                 restorable trash batch instead of being deleted.",
            );
            ui.horizontal(|ui| {
                if ui.button("Refresh").clicked()
                {
                    self.refresh_trash();
                }
                ui.checkbox(&mut self.force_trash_restore, "Replace files that exist now")
                    .on_hover_text(
                        "Without this, a restore refuses before moving anything when an original \
                         path already exists.",
                    );
            });
            if self.trash_batches.is_empty()
            {
                ui.weak("Trash is empty.");
                return;
            }
            let mut restore: Option<String> = None;
            for batch in self.trash_batches.iter().take(TRASH_VISIBLE_BATCHES)
            {
                ui.horizontal(|ui| {
                    ui.monospace(&batch.name);
                    ui.weak(format!(
                        "{} item(s), {} — {}",
                        batch.entries.len(),
                        human_bytes(batch.bytes),
                        human_datetime(batch.created_unix)
                    ));
                    if ui.small_button("restore").clicked()
                    {
                        restore = Some(batch.name.clone());
                    }
                });
            }
            if self.trash_batches.len() > TRASH_VISIBLE_BATCHES
            {
                ui.weak(format!(
                    "{} more batch(es) not shown",
                    self.trash_batches.len() - TRASH_VISIBLE_BATCHES
                ));
            }
            if let Some(name) = restore
            {
                self.request_restore_trash(&name);
            }
            if ui
                .button("Empty all trash")
                .on_hover_text("Permanently delete every trash batch; cannot be undone")
                .clicked()
            {
                self.request_empty_trash();
            }
        });
        ui.collapsing("State backups", |ui| {
            if !self.state_backups_checked
            {
                self.refresh_state_backups();
            }
            ui.label(
                "Verified snapshots of profiles, mod configs, settings and metadata. Game files \
                 and the mod library keep their own journals, trash, environment and version \
                 backups.",
            );
            ui.weak(format!(
                "Automatic snapshots: {}; keep {} (config: state_backup_mode/state_backup_keep)",
                crate::settings::state_backup_mode(),
                crate::settings::state_backup_keep()
            ));
            ui.horizontal(|ui| {
                if ui.button("Create now").clicked()
                {
                    self.create_state_backup_now();
                }
                if ui.button("Refresh").clicked()
                {
                    self.refresh_state_backups();
                }
                if ui.button("Verify").clicked()
                {
                    self.verify_state_backup_selected();
                }
                if ui.button("Prune").clicked()
                {
                    self.prune_state_backups_now();
                }
            });
            if self.state_backups.is_empty()
            {
                ui.weak("No state backups yet.");
                return;
            }
            let mut restore: Option<String> = None;
            for backup in self.state_backups.iter().take(HEALTH_LIST_LIMIT)
            {
                ui.horizontal(|ui| {
                    let selected = self.state_backup_selected == backup.id;
                    if ui.selectable_label(selected, &backup.id).clicked()
                    {
                        self.state_backup_selected = backup.id.clone();
                    }
                    ui.weak(format!(
                        "{} file(s), {} — {}{}",
                        backup.files,
                        human_bytes(backup.bytes),
                        backup.reason,
                        if backup.in_progress { " [incomplete]" } else { "" }
                    ));
                    if ui.small_button("restore").clicked()
                    {
                        restore = Some(backup.id.clone());
                    }
                });
                if let Some(error) = &backup.error
                {
                    ui.weak(format!("error: {error}"));
                }
            }
            if let Some(id) = restore
            {
                self.request_restore_state_backup(&id);
            }
        });
        let Some(report) = &self.doctor else {
            ui.label("No doctor report yet.");
            return;
        };
        ui.label(format!(
            "{} error(s), {} warning(s), {} info(s)",
            report.summary.errors, report.summary.warnings, report.summary.infos
        ));
        ui.label(format!("Profile: {}", report.profile));
        if let Some(activated) = &report.activated_profile
        {
            ui.label(format!("Activated ModLoader profile: {activated}"));
        }
        ui.separator();
        let mut shown = 0usize;
        for finding in &report.findings
        {
            if finding.suppressed && !self.doctor_show_suppressed
            {
                continue;
            }
            shown += 1;
            let title = format!("[{}] {}", finding.severity.label(), finding.title);
            ui.collapsing(title, |ui| {
                ui.label(&finding.detail);
                for evidence in &finding.evidence
                {
                    ui.label(evidence);
                }
                if let Some(fix) = &finding.suggested_fix
                {
                    ui.colored_label(ui.visuals().warn_fg_color, fix);
                }
            });
        }
        if shown == 0
        {
            ui.label("No findings.");
        }
        ui.separator();
        if let Some(journal) = &report.latest_journal
        {
            ui.label(format!("Latest journal: {journal}"));
        }
        if let Some(last_run) = &report.last_run
        {
            ui.label(format!(
                "Last run: {} ({}, exit {:?}, {} ms)",
                last_run.txid,
                last_run.result,
                last_run.exit_code,
                last_run.duration_ms.unwrap_or(0)
            ));
        }
    }
}


impl SanAndreasModUi
{

    /// The SA dependency catalog's present/missing rows.
    fn dependency_catalog_panel(&mut self, ui: &mut egui::Ui)
    {
        let is_sa = discover_install_at(&self.game_root())
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if !is_sa
        {
            ui.weak("The dependency catalog covers GTA SA only.");
            return;
        }
        for status in collect_dependency_status(&self.game_root())
        {
            self.dependency_row_ui(ui, &status);
        }
    }
}


impl SanAndreasModUi
{

    fn dependency_row_ui(&mut self, ui: &mut egui::Ui, status: &DependencyStatus)
    {
        let state = if status.found { "present" } else { "missing" };
        let label = format!(
            "[{state}] {}{}",
            status.name,
            if status.optional { " (optional)" } else { "" }
        );
        ui.monospace(label);
        if status.found
        {
            return;
        }
        if !status.has_source
        {
            ui.weak("no fetch source configured in the dependency catalog");
            return;
        }
        let confirming = self.pending_fetch.as_deref() == Some(status.id.as_str());
        let label = if confirming { "Confirm fetch" } else { "Fetch" };
        if ui
            .button(label)
            .on_hover_text("Downloads only after a second click; HTTPS and SHA-256 verified")
            .clicked()
        {
            self.confirm_dependency_fetch(
                status,
                if confirming
                {
                    FetchConfirmation::Download
                }
                else
                {
                    FetchConfirmation::Arm
                },
            );
        }
    }
}

/// Whether the fetch button is being armed or confirmed.
#[derive(Clone, Copy)]
enum FetchConfirmation
{
    Arm,
    Download,
}

impl FetchConfirmation
{
    fn is_armed(self) -> bool
    {
        return matches!(self, FetchConfirmation::Arm);
    }
}


impl SanAndreasModUi
{

    /// The two-click fetch confirmation: the first click arms the second.
    fn confirm_dependency_fetch(
        &mut self,
        status: &DependencyStatus,
        confirmation: FetchConfirmation,
    )
    {
        if confirmation.is_armed()
        {
            self.pending_fetch = Some(status.id.clone());
            self.status = format!("click Confirm fetch to download {}", status.name);
            return;
        }
        self.pending_fetch = None;
        let game_root = self.game_root();
        match fetch_dependency(
            &game_root,
            &status.id,
            DependencyFetch {
                confirmed: true,
                allow_unverified: false,
                url_override: None,
                sha_override: None,
            },
        )
        {
            Ok(path) =>
            {
                self.last_error = None;
                self.status = format!("fetched {}", path.display());
            }
            Err(err) => self.record_error(err),
        }
    }
}


impl SanAndreasModUi
{

    fn health_save_sets_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.collapsing("Save sets and sessions", |ui| {
            let sets = self.save_panel.sets.clone();
            let sessions = self.save_panel.sessions.clone();
            let revisions = self.save_panel.detail.as_ref().map(|index| {
                (
                    index.name.clone(),
                    index.revisions.clone(),
                    index.active.clone(),
                )
            });
            let bound_set = self.selected_profile_save_set();
            let selected_profile = self.selected_profile.clone();
            let mut refresh = false;
            let mut recover = false;
            let mut create = false;
            let mut capture = false;
            let mut unbind = false;
            let mut bind: Option<String> = None;
            let mut load_set: Option<String> = None;
            let mut run_diff = false;
            let mut link_artifact: Option<(String, String)> = None;
            let mut unlink_artifact: Option<(String, String, String, std::path::PathBuf)> =
                None;
            let mut import_snapshot: Option<String> = None;
            ui.horizontal(|ui| {
                if ui
                    .button("Refresh")
                    .on_hover_text("Reload save sets, revisions and session history")
                    .clicked()
                {
                    refresh = true;
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.inputs.save.new_set)
                        .hint_text("new save set")
                        .desired_width(MEDIUM_FIELD_WIDTH),
                );
                if ui
                    .button("Create from live")
                    .on_hover_text("Snapshot the current live saves into a new save set")
                    .clicked()
                {
                    create = true;
                }
            });
            match &bound_set
            {
                Some(set) =>
                {
                    ui.weak(format!("{selected_profile} binds {set}"));
                    ui.horizontal(|ui| {
                        if ui
                            .button("Capture live into bound set")
                            .on_hover_text(
                                "Add the current live saves as a new revision of the bound set",
                            )
                            .clicked()
                        {
                            capture = true;
                        }
                        if ui.button("Unbind").clicked()
                        {
                            unbind = true;
                        }
                    });
                }
                None =>
                {
                    ui.weak(format!(
                        "{selected_profile} does not bind a save set"
                    ));
                }
            }
            if sets.is_empty()
            {
                ui.weak("No save sets.");
            }
            for set in &sets
            {
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{}: {} revision(s), active {}",
                        set.name,
                        set.revisions,
                        set.active.as_deref().unwrap_or("(none)")
                    ));
                    if ui
                        .small_button("Bind")
                        .on_hover_text("Bind this set to the selected profile")
                        .clicked()
                    {
                        bind = Some(set.name.clone());
                    }
                    if ui
                        .small_button("Revisions")
                        .on_hover_text("List revisions and compare two of them")
                        .clicked()
                    {
                        load_set = Some(set.name.clone());
                    }
                });
            }
            if let Some((name, revisions, active)) = &revisions
            {
                ui.separator();
                ui.label(format!("Revisions of {name}"));
                if revisions.is_empty()
                {
                    ui.weak("No revisions.");
                }
                ui.horizontal(|ui| {
                    ui.weak("From / To");
                    ui.weak("revision");
                    ui.label("link artifact as:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.inputs.artifact_provider)
                            .hint_text("provider")
                            .desired_width(COMPACT_FIELD_WIDTH),
                    );
                    ui.add(
                        egui::TextEdit::singleline(&mut self.inputs.artifact_format)
                            .hint_text("format")
                            .desired_width(COMPACT_FIELD_WIDTH),
                    );
                    if ui
                        .button("Import snapshot…")
                        .on_hover_text(
                            "Import a directory as a new revision using the provider above \
                             (runtime, emulator, input-lab or xvpe)",
                        )
                        .clicked()
                    {
                        import_snapshot = Some(name.clone());
                    }
                });
                for revision in revisions
                {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.save_panel.diff_from, Some(revision.id.clone()), "");
                        ui.radio_value(&mut self.save_panel.diff_to, Some(revision.id.clone()), "");
                        ui.label(format!(
                            "{} {} [{}] {}{}{}{}",
                            revision.id,
                            revision.reason,
                            revision.source,
                            revision
                                .label
                                .as_deref()
                                .map(|label| format!("— {label} "))
                                .unwrap_or_default(),
                            if active.as_deref() == Some(revision.id.as_str())
                            {
                                "(active)"
                            }
                            else
                            {
                                ""
                            },
                            if revision.linked_artifacts.is_empty()
                            {
                                String::new()
                            }
                            else
                            {
                                format!(
                                    " · artifacts: {}",
                                    revision
                                        .linked_artifacts
                                        .iter()
                                        .map(|artifact| artifact.provider.as_str())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )
                            },
                            revision
                                .save_metadata
                                .as_ref()
                                .map(|metadata| format!(
                                    " · {}{}",
                                    metadata
                                        .money
                                        .map(|money| format!("${money} "))
                                        .unwrap_or_default(),
                                    metadata
                                        .missions
                                        .map(|missions| format!("{missions} mission(s)"))
                                        .unwrap_or_default()
                                ))
                                .unwrap_or_default()
                        ));
                        if ui
                            .small_button("Link…")
                            .on_hover_text("Link an external experiment artifact to this revision")
                            .clicked()
                        {
                            link_artifact = Some((name.clone(), revision.id.clone()));
                        }
                        for artifact in &revision.linked_artifacts
                        {
                            if ui
                                .small_button(format!("× {}", artifact.provider))
                                .on_hover_text(format!(
                                    "Unlink {}\n{}",
                                    artifact.path,
                                    artifact.sha256
                                ))
                                .clicked()
                            {
                                unlink_artifact = Some((
                                    name.clone(),
                                    revision.id.clone(),
                                    artifact.provider.clone(),
                                    std::path::PathBuf::from(&artifact.path),
                                ));
                            }
                        }
                    });
                }
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                if ui
                    .add_enabled(
                        self.save_panel.diff_from.is_some() && self.save_panel.diff_to.is_some(),
                        egui::Button::new("Diff selected"),
                    )
                    .on_hover_text("Compare the two selected revisions' save manifests")
                    .clicked()
                {
                    run_diff = true;
                }
                let diff_report = self.save_panel.diff_report.clone();
                if let Some(diff) = &diff_report
                {
                    render_save_set_diff(ui, diff);
                }
            }
            let active: Vec<&SaveSession> = sessions
                .iter()
                .filter(|session| session.state != "finalized")
                .collect();
            if active.is_empty()
            {
                ui.weak("No interrupted save session.");
            }
            else
            {
                let warn = ui.visuals().warn_fg_color;
                for session in &active
                {
                    ui.colored_label(
                        warn,
                        format!(
                            "Interrupted: {} (set {}, state {})",
                            session.session_id, session.save_set, session.state
                        ),
                    );
                }
                if ui
                    .button("Recover interrupted session")
                    .on_hover_text(
                        "Capture the progress made in the game, then restore the pre-session live saves",
                    )
                    .clicked()
                {
                    recover = true;
                }
            }
            for session in sessions.iter().take(SESSION_LIST_LIMIT)
            {
                ui.weak(format!(
                    "{}  set={}  state={}{}{}",
                    session.session_id,
                    session.save_set,
                    session.state,
                    session
                        .game.exit_code
                        .map(|code| format!("  exit={code}"))
                        .unwrap_or_default(),
                    session
                        .result_diff
                        .as_ref()
                        .map(|diff| format!(
                            "  +{} ~{} -{} save file(s)",
                            diff.added, diff.changed, diff.removed
                        ))
                        .unwrap_or_default()
                ));
            }
            if refresh
            {
                self.refresh_save_sessions();
            }
            if create
            {
                self.create_save_set_from_live();
            }
            if let Some(set) = bind
            {
                self.bind_save_set(&set);
            }
            if capture
            {
                self.capture_bound_save_set();
            }
            if unbind
            {
                self.unbind_save_set();
            }
            if recover
            {
                self.request_recover_save_sessions();
            }
            if let Some(name) = load_set
            {
                match read_save_set_index(&self.game_root(), &name)
                {
                    Ok(index) => self.show_save_set_index(index),
                    Err(err) => self.record_error(err),
                }
            }
            if let Some(set) = import_snapshot
            {
                self.import_snapshot_from_ui(&set);
            }
            if let Some((set, revision)) = link_artifact
            {
                self.link_artifact_from_ui(&set, &revision);
            }
            if let Some((set, revision, provider, path)) = unlink_artifact
            {
                self.unlink_artifact_from_ui(&set, &revision, &provider, &path);
            }
            if run_diff
                && let (Some(index), Some(from), Some(to)) = (
                    self.save_panel.detail.as_ref(),
                    self.save_panel.diff_from.as_deref(),
                    self.save_panel.diff_to.as_deref(),
                )
            {
                match diff_save_revisions(&self.game_root(), &index.name, from, to)
                {
                    Ok(diff) => self.save_panel.diff_report = Some(diff),
                    Err(err) => self.record_error(err),
                }
            }
        });
    }
}


impl SanAndreasModUi
{

    fn show_save_set_index(&mut self, index: SaveSetIndex)
    {
        self.save_panel.diff_from =
            index.revisions.first().map(|revision| revision.id.clone());
        self.save_panel.diff_to = index
            .active
            .clone()
            .or_else(|| index.revisions.last().map(|revision| revision.id.clone()));
        self.save_panel.detail = Some(index);
        self.save_panel.diff_report = None;
        self.last_error = None;
    }
}


impl SanAndreasModUi
{

    fn health_update_status_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.collapsing("Update status (library)", |ui| {
            ui.horizontal(|ui| {
                if ui
                    .button("Read cache")
                    .on_hover_text("Reload the last `update check` results")
                    .clicked()
                {
                    self.refresh_update_status();
                }
                if ui
                    .button("Check now")
                    .on_hover_text("Query every confirmed update source")
                    .clicked()
                {
                    self.check_updates_now(ui.ctx());
                }
                if ui
                    .button("Detect sources")
                    .on_hover_text(
                        "Scan readmes and notes for Nexus/GitHub links; stored unconfirmed",
                    )
                    .clicked()
                {
                    self.request_detect_all_update_sources();
                }
                let has_batch = self
                    .update.last_batch
                    .as_ref()
                    .map(|batch| batch.items.iter().any(|item| item.status.starts_with("applied")))
                    .unwrap_or(false);
                if ui
                    .add_enabled(has_batch, egui::Button::new("Roll back last batch"))
                    .on_hover_text(
                        "Restore every mod applied by the newest update batch",
                    )
                    .clicked()
                {
                    self.request_rollback_update_batch();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Check scope");
                let previous = self.update.scope.clone();
                egui::ComboBox::from_id_salt("update_scope")
                    .selected_text(
                        if self.update.scope == "profile"
                        {
                            "Active profile"
                        }
                        else
                        {
                            "Whole imported library"
                        },
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.update.scope,
                            "library".to_string(),
                            "Whole imported library",
                        );
                        ui.selectable_value(
                            &mut self.update.scope,
                            "profile".to_string(),
                            "Active profile",
                        );
                    });
                if self.update.scope != previous
                {
                    self.save_update_check_settings();
                }
            });
            if ui
                .checkbox(
                    &mut self.update.on_start,
                    "Check when the manager starts",
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            if ui
                .add(
                    egui::DragValue::new(&mut self.update.interval_minutes)
                        .range(0..=MAX_UPDATE_INTERVAL_MINUTES)
                        .suffix(" min between automatic checks"),
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            if ui
                .checkbox(
                    &mut self.update.stop_on_error,
                    "Update all stops at the first failure",
                )
                .changed()
            {
                self.save_update_check_settings();
            }
            ui.weak(
                "Saved to the user config; schedule and scope changes apply on the next \
                 manager start.",
            );
            let nexus_source = nexus_api_key().source;
            match nexus_source
            {
                "none" =>
                {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Nexus API key not configured; `update auth set` enables Nexus checks.",
                    );
                }
                "environment" =>
                {
                    ui.colored_label(
                        ui.visuals().warn_fg_color,
                        "Nexus API key comes from the environment; prefer `update auth set` \
                         so it lives in Windows Credential Manager.",
                    );
                }
                _ =>
                {
                    ui.weak("Nexus API key: configured in Windows Credential Manager");
                }
            }
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.nexus_key_input)
                        .password(true)
                        .hint_text("Nexus API key")
                        .desired_width(WIDE_FIELD_WIDTH),
                );
                if ui.button("Save key").clicked()
                {
                    self.save_nexus_key_from_ui();
                }
                if ui.button("Clear key").clicked()
                {
                    self.clear_nexus_key_from_ui();
                }
            });
            if !self.update.batches.is_empty()
            {
                egui::CollapsingHeader::new(format!(
                    "Recent batches ({})",
                    self.update.batches.len()
                ))
                .id_salt("update_batches")
                .default_open(false)
                .show(ui, |ui| {
                    let mut rollback: Option<String> = None;
                    for batch in self.update.batches.iter().take(HEALTH_LIST_LIMIT)
                    {
                        ui.horizontal(|ui| {
                            ui.monospace(batch.batch_id.as_str());
                            ui.label(batch.status.as_str());
                            let applied = batch
                                .items
                                .iter()
                                .filter(|item| item.status.starts_with("applied"))
                                .count();
                            ui.weak(format!(
                                "{applied}/{} applied",
                                batch.items.len()
                            ));
                            if applied > 0
                                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                                && ui
                                    .small_button("Roll back")
                                    .on_hover_text(
                                        "Restore this batch's applied mods to their captured versions",
                                    )
                                    .clicked()
                            {
                                rollback = Some(batch.batch_id.clone());
                            }
                        });
                    }
                    if let Some(batch_id) = rollback
                    {
                        self.request_rollback_batch_id(&batch_id);
                    }
                });
            }
            let Some(cache) = self.update.status.as_ref() else {
                ui.weak("No update check has run yet.");
                return;
            };
            if cache.is_empty()
            {
                ui.weak("No update cache entries. Run Check now.");
                return;
            }
            let mut rows: Vec<&UpdateCheckItem> = cache.values().collect();
            rows.sort_by(|left, right| left.mod_id.cmp(&right.mod_id));
            let warn = ui.visuals().warn_fg_color;
            for item in rows
            {
                ui.horizontal(|ui| {
                    ui.monospace(item.mod_id.as_str());
                    let color = if item.status == "update-available"
                    {
                        warn
                    }
                    else
                    {
                        ui.visuals().text_color()
                    };
                    ui.colored_label(color, item.status.as_str());
                    let current = item.current_version.as_deref().unwrap_or("(unknown)");
                    ui.label(format!("{current} → {}", item.latest_version));
                    ui.weak(format!("[{}]", item.source_kind));
                });
                if let Some(evidence) = item.evidence.as_deref()
                {
                    ui.weak(evidence);
                }
            }
        });
    }
}


/// The selected save-set diff: totals, progress between the two revisions'
/// saves, and the per-root file changes.
fn render_save_set_diff(ui: &mut egui::Ui, diff: &SaveSetDiff)
{
    ui.weak(format!(
        "{} → {}: +{} -{} ~{} ({} unchanged)",
        diff.from,
        diff.to,
        diff.files.added,
        diff.files.removed,
        diff.files.changed,
        diff.files.unchanged
    ));
    if let (Some(before), Some(after)) = (&diff.from_save, &diff.to_save)
    {
        ui.weak(format!(
            "money {} → {}, missions {} → {}",
            before
                .money
                .map(|money| format!("${money}"))
                .unwrap_or_else(|| "?".to_string()),
            after
                .money
                .map(|money| format!("${money}"))
                .unwrap_or_else(|| "?".to_string()),
            before
                .missions
                .map(|missions| missions.to_string())
                .unwrap_or_else(|| "?".to_string()),
            after
                .missions
                .map(|missions| missions.to_string())
                .unwrap_or_else(|| "?".to_string())
        ));
    }
    for root in &diff.roots
    {
        for file in &root.added
        {
            ui.label(format!("  + {}", file.path));
        }
        for file in &root.removed
        {
            ui.label(format!("  - {}", file.path));
        }
        for change in &root.changed
        {
            ui.label(format!("  ~ {}", change.path));
        }
    }
}
/// The saves grid starts at 120 px; provenance lists ten records.
const SAVES_GRID_WIDTH: f32 = 120.0;
const PROVENANCE_LIST_LIMIT: usize = 10;

impl SanAndreasModUi
{
    /// The Saves tab: policy, discovered slots, manual snapshots and provenance.
    pub(super) fn saves_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.horizontal(|ui| {
            ui.heading("Saves");
            if ui.button("Refresh").clicked()
            {
                self.refresh_saves();
            }
            if ui.button("Snapshot now").clicked()
            {
                self.snapshot_saves_now();
            }
            if ui
                .button("Record current saves")
                .on_hover_text("Record current saves under the selected profile (for manual launches)")
                .clicked()
            {
                self.record_saves_now();
            }
            if ui
                .button("Save editor")
                .on_hover_text("Inspect and edit every field of a GTA SA save")
                .clicked()
            {
                self.save_editor.open = true;
            }
        });
        let Some(policy) = &self.save_panel.policy else {
            ui.label("No save policy resolved yet.");
            return;
        };
        ui.label(format!(
            "Mode: {}   Retention: {}",
            policy.mode.label(),
            policy.retention
        ));
        ui.label(format!(
            "Save root: {}",
            policy
                .save_root
                .as_ref()
                .map(|path| path.display().to_string())
                .unwrap_or_else(|| "(not found)".to_string())
        ));
        ui.label(format!("Backup dir: {}", policy.backup_dir.display()));
        ui.collapsing("Profile save policy", |ui| {
            ui.horizontal(|ui| {
                ui.label("mode");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.save.mode)
                        .hint_text("off|snapshot|prompt"),
                );
                ui.label("retention");
                ui.add_sized(
                    [COMPACT_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.save.retention_input),
                );
            });
            ui.horizontal(|ui| {
                ui.label("save root");
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.save.root_input),
                );
            });
            ui.horizontal(|ui| {
                ui.label("backup dir");
                ui.add_sized(
                    [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.save.backup_dir_input),
                );
            });
            ui.horizontal(|ui| {
                if ui.button("Save policy").clicked()
                {
                    self.save_profile_save_policy_from_ui();
                }
                if ui.button("Clear override").clicked()
                {
                    self.clear_profile_save_policy();
                }
            });
        });
        ui.separator();
        ui.strong("Save → profile");
        ui.label("Reconstruct which mod archives were near a save's timestamp (inference, not a record).");
        let mut reconstruct = false;
        ui.horizontal(|ui| {
            ui.add_sized(
                [LAUNCH_ARGS_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.save.query)
                    .hint_text("save path or GTASAsf2.b (blank = newest)"),
            );
            reconstruct = ui.button("Reconstruct").clicked();
        });
        if reconstruct
        {
            self.reconstruct_from_save_input();
        }
        if let Some(summary) = self.summaries.reconstruction.clone()
        {
            ui.monospace(summary);
        }
        ui.separator();
        ui.heading("Snapshots");
        ui.checkbox(
            &mut self.save_panel.force_restore,
            "Allow overwriting newer saves",
        )
        .on_hover_text("Without this, restoring a snapshot refuses when the live save is newer");
        if self.save_panel.snapshots.is_empty()
        {
            ui.label("No save snapshots yet.");
        }
        else
        {
            for snapshot in self.save_panel.snapshots.clone()
            {
                ui.horizontal(|ui| {
                    ui.monospace(format!(
                        "{}  {}  {} file(s)  {}",
                        snapshot.id,
                        human_datetime(snapshot.created_unix),
                        snapshot.files,
                        human_bytes(snapshot.bytes)
                    ));
                    if ui.button("Restore").clicked()
                    {
                        self.request_restore_save_snapshot(&snapshot.id);
                    }
                });
            }
        }
        ui.separator();
        ui.separator();
        ui.heading("Save slots");
        if self.save_panel.files.is_empty()
        {
            ui.label("No GTASAsf*.b saves found.");
        }
        else
        {
            let mut open_editor: Option<String> = None;
            egui::Grid::new("saves_grid")
                .striped(true)
                .min_col_width(SAVES_GRID_WIDTH)
                .show(ui, |ui| {
                    ui.label("Save");
                    ui.label("Slot");
                    ui.label("Bytes");
                    ui.label("Modified");
                    ui.label("Editor");
                    ui.end_row();
                    for save in &self.save_panel.files
                    {
                        ui.monospace(&save.name);
                        ui.monospace(
                            save.slot
                                .map(|slot| slot.to_string())
                                .unwrap_or_else(|| "?".to_string()),
                        );
                        ui.monospace(save.size.to_string());
                        ui.monospace(save.mtime_unix.to_string());
                        if ui.small_button("Edit").clicked()
                        {
                            open_editor = Some(save.path.clone());
                        }
                        ui.end_row();
                    }
                });
            if let Some(path) = open_editor
            {
                self.open_save_editor_for(&path);
            }
        }
        ui.separator();
        ui.heading("Provenance");
        if self.save_panel.provenance.is_empty()
        {
            ui.label("No save provenance recorded yet.");
        }
        else
        {
            for record in self.save_panel.provenance.iter().rev().take(PROVENANCE_LIST_LIMIT)
            {
                ui.monospace(record.to_string());
            }
        }
    }
}

impl SanAndreasModUi
{
    /// Descriptor-driven Game page: the selected install, its variants, the
    /// placement rules currently in force, and known installs to switch to.
    pub(super) fn game_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Game");
        ui.label("The selected install, its launch variants, and the placement rules the manager applies.");
        ui.separator();

        let current_root = self.inputs.game_root.trim().to_string();
        let instances = load_instances();
        if !instances.is_empty()
        {
            ui.strong("Known installs");
            let mut forget: Option<String> = None;
            for instance in &instances
            {
                let selected = instance.root == current_root;
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            selected,
                            format!("{}  ({})", instance.display_name, instance.root),
                        )
                        .clicked()
                    {
                        self.inputs.game_root = instance.root.clone();
                        self.inputs.variant.clear();
                        // Keep the registry's last-used install in step with the
                        // UI, so a later CLI invocation resolves the same root.
                        mark_instance_used(&instance.id);
                        self.refresh();
                    }
                    if ui
                        .small_button("forget")
                        .on_hover_text(
                            "Remove this install from the registry; the game files are untouched",
                        )
                        .clicked()
                    {
                        forget = Some(instance.id.clone());
                    }
                });
            }
            if let Some(id) = forget
            {
                self.forget_instance(&id);
            }
            ui.separator();
        }

        let Some(install) = discover_install_at(&self.game_root()) else {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "No supported game install detected at the selected folder.",
            );
            ui.label("Pick the install folder above, or record installs with `games --register`.");
            return;
        };

        ui.strong(&install.display_name);
        ui.monospace(format!("adapter: {}", install.adapter.as_str()));
        ui.monospace(format!("root   : {}", install.root));
        for evidence in &install.evidence
        {
            ui.weak(evidence);
        }
        if ui
            .button("Register this install")
            .on_hover_text(
                "Record this folder in the instance registry so it can be switched to by id \
                 later and used as the last-used default",
            )
            .clicked()
        {
            self.register_current_install();
        }

        ui.separator();
        ui.strong("Vortex downloads");
        ui.label(
            "Import this game's archives from %APPDATA%\\Vortex\\downloads. Vortex keeps the \
             archives; the manager analyzes and copies them into its own library, using the \
             filename's name, version and Nexus id.",
        );
        if ui
            .button("Import Vortex downloads")
            .on_hover_text("Runs in the background; already-imported archives are skipped")
            .clicked()
        {
            self.import_vortex_downloads_now(ui.ctx());
        }

        ui.separator();
        ui.strong("Steam launch prompt");
        ui.label(
            "Install a three-choice prompt for every supported Steam game: run without mods, \
             open the manager, or launch the active profile. Steam must be closed while the \
             launch options are written; the previous localconfig.vdf is backed up.",
        );
        ui.horizontal(|ui| {
            if ui
                .button("Install for all Steam games")
                .on_hover_text(
                    "Writes the launch option for every supported install Steam knows about",
                )
                .clicked()
            {
                self.install_steam_launch_prompt();
            }
            if ui
                .button("Check status")
                .on_hover_text("Show how many supported apps currently point at the prompt")
                .clicked()
            {
                self.check_steam_launch_prompt();
            }
            if ui
                .button("Remove")
                .on_hover_text("Restore the launch options recorded before installation")
                .clicked()
            {
                self.remove_steam_launch_prompt();
            }
        });
        if let Some(summary) = &self.summaries.steam_intercept
        {
            ui.weak(summary);
        }

        ui.separator();
        ui.strong("Variants");
        for variant in &install.variants
        {
            let active = if self.inputs.variant.is_empty()
            {
                "default"
            }
            else if self.inputs.variant == variant.id
            {
                "selected"
            }
            else
            {
                ""
            };
            ui.label(format!(
                "{} ({}) {}",
                variant.display_name, variant.id, active
            ));
            ui.weak(format!("executables: {}", variant.executables.join(", ")));
            ui.weak(format!(
                "placement {} · deployment {} · load order {} · conflict {}",
                variant.strategies.placement,
                variant.strategies.deployment,
                variant.strategies.load_order,
                variant.strategies.conflict
            ));
            ui.weak(format!(
                "launch {} · saves {} · bootstrap {}",
                variant.strategies.launch,
                variant.strategies.saves,
                variant.strategies.bootstrap
            ));
            if !variant.episodes.is_empty()
            {
                ui.weak(format!("episodes: {}", variant.episodes.join(", ")));
            }
            if ui
                .button("Profile for this variant")
                .on_hover_text(
                    "Create a profile bound to this launch variant; the name comes from the New \
                     profile box, or the variant id, with a suffix when taken",
                )
                .clicked()
            {
                self.create_profile_for_variant(&variant.id);
            }
        }
        ui.weak("Use the Variant selector in the header to change the launch target.");

        ui.separator();
        ui.strong("Placement");
        for line in install.adapter.placement_rules()
        {
            ui.label(format!("• {line}"));
        }

        if install.adapter.has_openiv_scaffold_use()
        {
            ui.separator();
            ui.strong("OpenIV package (.oiv)");
            ui.label(
                "RPF/IMG edits stay manual: build a scaffold, apply it in OpenIV, then re-import \
                 loose results if the manager should track them.",
            );
            let mod_ids: Vec<String> = self
                .state
                .mods
                .iter()
                .map(|item| item.config.id.clone())
                .collect();
            ui.horizontal(|ui| {
                ui.label("Mod");
                egui::ComboBox::from_id_salt("oiv_mod")
                    .selected_text(if self.inputs.oiv.mod_id.is_empty() {
                        "(pick a mod)"
                    } else {
                        self.inputs.oiv.mod_id.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for id in &mod_ids
                        {
                            ui.selectable_value(
                                &mut self.inputs.oiv.mod_id,
                                id.clone(),
                                id,
                            );
                        }
                    });
                ui.label("Archive");
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.oiv.archive),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Destination");
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.oiv.destination)
                        .hint_text("folder inside the archive (blank = archive root)"),
                );
                if ui
                    .button("Export .oiv…")
                    .on_hover_text(
                        "Writes files/, assembly.xml, plan.json and README.txt under \
                         .sa-mod-manager/oiv/",
                    )
                    .clicked()
                {
                    self.export_oiv_from_ui();
                }
                ui.checkbox(&mut self.inputs.oiv.all_files, "Include all files")
                    .on_hover_text(
                        "Package every file, not only recognized content extensions (needed for \
                         some configs and text files)",
                    );
            });
        }

        if install.adapter.has_sa_runtime_mechanics()
        {
            ui.separator();
            ui.collapsing("Dependencies (SA catalog)", |ui| {
                for status in collect_dependency_status(&self.game_root())
                {
                    let state = if status.found { "present" } else { "missing" };
                    ui.monospace(format!(
                        "[{state}] {}{}",
                        status.name,
                        if status.optional { " (optional)" } else { "" }
                    ));
                }
            });
        }
    }
}

/// The floating Save Editor window: browse typed save fields by block, search,
/// stage edits with validation, preview the staged diff, and write either in
/// place (with the verified backup) or to a derived file.
const SAVE_EDITOR_WIDTH: f32 = 900.0;
const SAVE_EDITOR_HEIGHT: f32 = 640.0;
const SAVE_EDITOR_PATH_WIDTH: f32 = 420.0;
const SAVE_EDITOR_VALUE_WIDTH: f32 = 140.0;
const SAVE_EDITOR_ADDRESS_WIDTH: f32 = 240.0;
const SAVE_EDITOR_ROW_HEIGHT: f32 = 22.0;
const SAVE_EDITOR_LIST_HEIGHT: f32 = 360.0;
const SAVE_EDITOR_ERROR_RED: u8 = 200;
const SAVE_EDITOR_OK_GREEN: u8 = 150;
const SAVE_EDITOR_CHANNEL_MIN: u8 = 64;

use super::san_andreas_mod_ui::{SaveEditorLoaded, SaveEditorRow, SaveEditorState};

/// One deferred Save Editor action, handled after the window closure so the
/// editor state is not borrowed by both the widgets and the edit engine.
enum SaveEditorAction
{
    Open(String),
    Apply,
    SaveAs(String),
    StageAddress(String, String),
    StagePreset(String),
}

impl SanAndreasModUi
{
    /// Open the Save Editor on one save path and load it immediately.
    pub(super) fn open_save_editor_for(&mut self, path: &str)
    {
        self.save_editor.open = true;
        self.save_editor.path_input = path.to_string();
        self.save_editor_load_path();
    }

    /// The Save Editor window, drawn while it is open.
    pub(super) fn save_editor_window(&mut self, ctx: &egui::Context)
    {
        if !self.save_editor.open
        {
            return;
        }
        let mut editor = std::mem::take(&mut self.save_editor);
        let mut action: Option<SaveEditorAction> = None;
        let mut open_window = true;
        save_editor_draw_window(ctx, &mut editor, &mut open_window, &mut action);
        editor.open = open_window;
        self.save_editor = editor;
        self.save_editor_handle_action(action);
    }

    fn save_editor_handle_action(&mut self, action: Option<SaveEditorAction>)
    {
        match action
        {
            None => {}
            Some(SaveEditorAction::Open(path)) =>
            {
                self.save_editor.path_input = path;
                self.save_editor_load_path();
            }
            Some(SaveEditorAction::Apply) => self.save_editor_apply(None),
            Some(SaveEditorAction::SaveAs(path)) =>
            {
                let trimmed = path.trim();
                if trimmed.is_empty()
                {
                    self.save_editor.error = Some("Save As needs an output path".to_string());
                }
                else
                {
                    self.save_editor_apply(Some(PathBuf::from(trimmed)));
                }
            }
            Some(SaveEditorAction::StageAddress(address, value)) =>
            {
                self.save_editor_stage_address(&address, &value);
            }
            Some(SaveEditorAction::StagePreset(name)) => self.save_editor_stage_preset(&name),
        }
    }

    fn save_editor_load_path(&mut self)
    {
        let path = self.save_editor.path_input.trim().to_string();
        match load_save_editor(&path)
        {
            Ok(loaded) =>
            {
                self.save_editor.loaded = Some(loaded);
                self.save_editor.edits.clear();
                self.save_editor.filtered.clear();
                self.save_editor.filter_signature.clear();
                self.save_editor.block_filter = None;
                self.save_editor.error = None;
                self.save_editor.message = Some(format!("opened {path}"));
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    fn save_editor_apply(&mut self, output: Option<PathBuf>)
    {
        let Some(loaded) = self.save_editor.loaded.as_ref() else {
            self.save_editor.error = Some("no save is loaded".to_string());
            return;
        };
        if self.save_editor.edits.is_empty()
        {
            self.save_editor.error = Some("no edits are staged".to_string());
            return;
        }
        let source = loaded.path.clone();
        let edits: Vec<(String, String)> = self
            .save_editor
            .edits
            .iter()
            .map(|(address, value)| (address.clone(), value.clone()))
            .collect();
        let result = match output.as_ref()
        {
            Some(destination) => edit_save(&source, Some(destination.as_path()), None, &edits),
            None => edit_save(&source, None, None, &edits),
        };
        match result
        {
            Ok(report) =>
            {
                let summary = format!(
                    "wrote {} change(s) to {}; backup {}; checksum {}",
                    report.changes.len(),
                    report.output,
                    report.backup.as_deref().unwrap_or("(none)"),
                    if report.checksum_ok { "ok" } else { "mismatch" }
                );
                let destination = if output.is_some()
                {
                    PathBuf::from(&report.output)
                }
                else
                {
                    source
                };
                self.save_editor.path_input = destination.display().to_string();
                self.save_editor_load_path();
                self.save_editor.message = Some(summary);
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    fn save_editor_stage_address(&mut self, address: &str, value: &str)
    {
        let address = address.trim();
        if address.is_empty()
        {
            self.save_editor.error = Some("enter an address to stage".to_string());
            return;
        }
        let Some(loaded) = self.save_editor.loaded.as_ref() else {
            self.save_editor.error = Some("no save is loaded".to_string());
            return;
        };
        match resolve(&loaded.save, address)
        {
            Ok(field) =>
            {
                let current = field.read(&loaded.save.bytes).unwrap_or_default();
                if value == current
                {
                    self.save_editor.edits.remove(address);
                    self.save_editor.message = Some(format!("{address} already holds that value"));
                }
                else
                {
                    self.save_editor
                        .edits
                        .insert(address.to_string(), value.to_string());
                    self.save_editor.message = Some(format!("staged {address} = {value}"));
                }
                self.save_editor.error = None;
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }

    fn save_editor_stage_preset(&mut self, name: &str)
    {
        let Some(loaded) = self.save_editor.loaded.as_ref() else {
            self.save_editor.error = Some("no save is loaded".to_string());
            return;
        };
        match preset_edits(&loaded.save, name)
        {
            Ok(preset) =>
            {
                let mut staged = 0usize;
                for (address, value) in preset
                {
                    let current = loaded.originals.get(&address).cloned().unwrap_or_default();
                    if value == current
                    {
                        self.save_editor.edits.remove(&address);
                    }
                    else
                    {
                        self.save_editor.edits.insert(address, value);
                        staged = staged.saturating_add(1);
                    }
                }
                self.save_editor.message =
                    Some(format!("staged preset {name} ({staged} write(s))"));
                self.save_editor.error = None;
            }
            Err(err) =>
            {
                self.save_editor.error = Some(err.to_string());
                self.save_editor.message = None;
            }
        }
    }
}

fn load_save_editor(path: &str) -> Result<SaveEditorLoaded, AppError>
{
    let path_buf = PathBuf::from(path);
    let save = read_save(&path_buf)?;
    let mut rows = Vec::new();
    let mut originals = BTreeMap::new();
    for entry in enumerate(&save)
    {
        let Ok(field) = resolve(&save, &entry.address) else {
            continue;
        };
        originals.insert(entry.address.clone(), entry.value.clone());
        rows.push(SaveEditorRow {
            address: entry.address,
            value: entry.value,
            block: field.block,
            kind: field.kind,
        });
    }
    let read_named = |address: &str| -> String {
        return resolve(&save, address)
            .ok()
            .and_then(|field| field.read(&save.bytes))
            .unwrap_or_default();
    };
    let version = read_named("header.version");
    let save_name = read_named("header.name");
    let summary = format!(
        "{} block(s); checksum {}; version {version}; name `{save_name}`",
        save.blocks.len(),
        if save.checksum_ok() { "ok" } else { "mismatch" }
    );
    let notes = save.notes.clone();
    return Ok(SaveEditorLoaded {
        path: path_buf,
        save,
        rows,
        originals,
        summary,
        notes,
    });
}

fn save_editor_draw_window(
    ctx: &egui::Context,
    editor: &mut SaveEditorState,
    open_window: &mut bool,
    action: &mut Option<SaveEditorAction>,
)
{
    egui::Window::new("Save Editor")
        .id(egui::Id::new("save_editor_window"))
        .open(open_window)
        .resizable(true)
        .default_size([SAVE_EDITOR_WIDTH, SAVE_EDITOR_HEIGHT])
        .show(ctx, |ui| {
            save_editor_top_bar(ui, editor, action);
            if action.is_some()
            {
                return;
            }
            save_editor_status(ui, editor);
            if editor.loaded.is_none()
            {
                ui.label("Open a save file to inspect and edit its blocks and fields.");
                return;
            }
            save_editor_controls(ui, editor, action);
            save_editor_staged(ui, editor);
            save_editor_new_address(ui, editor, action);
            save_editor_preset(ui, editor, action);
            save_editor_rows(ui, editor);
        });
}

fn save_editor_top_bar(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    ui.horizontal(|ui| {
        ui.label("Save file");
        ui.add_sized(
            [SAVE_EDITOR_PATH_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.path_input).hint_text("GTASAsf1.b"),
        );
        if ui.button("Open").clicked()
        {
            *action = Some(SaveEditorAction::Open(editor.path_input.trim().to_string()));
        }
    });
    if let Some(loaded) = editor.loaded.as_ref()
    {
        ui.monospace(&loaded.summary);
        ui.collapsing("Parser notes", |ui| {
            for note in &loaded.notes
            {
                ui.monospace(note);
            }
        });
    }
}

fn save_editor_status(ui: &mut egui::Ui, editor: &SaveEditorState)
{
    if let Some(error) = &editor.error
    {
        ui.colored_label(
            egui::Color32::from_rgb(
                SAVE_EDITOR_ERROR_RED,
                SAVE_EDITOR_CHANNEL_MIN,
                SAVE_EDITOR_CHANNEL_MIN,
            ),
            error,
        );
    }
    if let Some(message) = &editor.message
    {
        ui.colored_label(
            egui::Color32::from_rgb(
                SAVE_EDITOR_CHANNEL_MIN,
                SAVE_EDITOR_OK_GREEN,
                SAVE_EDITOR_CHANNEL_MIN,
            ),
            message,
        );
    }
}

fn save_editor_controls(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    let blocks: Vec<(usize, &'static str)> = editor
        .loaded
        .as_ref()
        .map(|loaded| {
            loaded
                .save
                .blocks
                .iter()
                .map(|block| (block.number, block.name))
                .collect()
        })
        .unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Search");
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.search).hint_text("address filter"),
        );
        let selected = match editor.block_filter
        {
            None => "All blocks".to_string(),
            Some(number) => blocks
                .iter()
                .find(|(candidate, _)| *candidate == number)
                .map(|(candidate, name)| format!("{candidate:2} {name}"))
                .unwrap_or_else(|| format!("block {number}")),
        };
        egui::ComboBox::from_id_salt("save_editor_block_filter")
            .selected_text(selected)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut editor.block_filter, None, "All blocks");
                for (number, name) in &blocks
                {
                    ui.selectable_value(
                        &mut editor.block_filter,
                        Some(*number),
                        format!("{number:2} {name}"),
                    );
                }
            });
    });
    ui.horizontal(|ui| {
        if ui.button("Apply in place (backup)").clicked()
        {
            *action = Some(SaveEditorAction::Apply);
        }
        ui.add_sized(
            [SAVE_EDITOR_PATH_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.output_input).hint_text("derived output path (Save As)"),
        );
        if ui.button("Save As").clicked()
        {
            *action = Some(SaveEditorAction::SaveAs(editor.output_input.clone()));
        }
        if ui.button("Discard edits").clicked()
        {
            editor.edits.clear();
            editor.message = None;
            editor.error = None;
        }
    });
}

fn save_editor_staged(ui: &mut egui::Ui, editor: &SaveEditorState)
{
    if editor.edits.is_empty()
    {
        ui.label("No staged edits.");
        return;
    }
    ui.collapsing(format!("Staged changes ({})", editor.edits.len()), |ui| {
        for (address, value) in &editor.edits
        {
            let old = editor
                .loaded
                .as_ref()
                .and_then(|loaded| loaded.originals.get(address))
                .map(String::as_str)
                .unwrap_or("?");
            ui.monospace(format!("{address}: {old} -> {value}"));
        }
    });
}

fn save_editor_new_address(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    ui.horizontal(|ui| {
        ui.label("Address");
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.new_address)
                .hint_text("player_info.money or block.16.u32.0x148"),
        );
        ui.label("Value");
        ui.add_sized(
            [SAVE_EDITOR_VALUE_WIDTH, ROW_HEIGHT],
            egui::TextEdit::singleline(&mut editor.new_value),
        );
        if ui.button("Stage").clicked()
        {
            *action = Some(SaveEditorAction::StageAddress(
                editor.new_address.trim().to_string(),
                editor.new_value.trim().to_string(),
            ));
        }
    });
}

fn save_editor_preset(
    ui: &mut egui::Ui,
    editor: &mut SaveEditorState,
    action: &mut Option<SaveEditorAction>,
)
{
    let presets = preset_list();
    let last = presets.len().saturating_sub(1);
    let choice = editor.preset_choice.min(last);
    let Some(selected) = presets.get(choice) else {
        return;
    };
    let selected_name = selected.name;
    ui.horizontal(|ui| {
        ui.label("Preset");
        egui::ComboBox::from_id_salt("save_editor_preset")
            .selected_text(format!("{} — {}", selected.name, selected.description))
            .show_ui(ui, |ui| {
                for (index, preset) in presets.iter().enumerate()
                {
                    ui.selectable_value(
                        &mut editor.preset_choice,
                        index,
                        format!("{} — {}", preset.name, preset.description),
                    );
                }
            });
        if ui.button("Stage preset").clicked()
        {
            *action = Some(SaveEditorAction::StagePreset(selected_name.to_string()));
        }
    });
}

fn save_editor_rows(ui: &mut egui::Ui, editor: &mut SaveEditorState)
{
    let signature = format!("{:?}|{}", editor.block_filter, editor.search);
    if editor.filter_signature != signature
    {
        save_editor_refilter(editor, &signature);
    }
    let total = editor.filtered.len();
    ui.label(format!("{total} field(s)"));
    egui::ScrollArea::vertical()
        .id_salt("save_editor_rows")
        .max_height(SAVE_EDITOR_LIST_HEIGHT)
        .auto_shrink([false, false])
        .show_rows(ui, SAVE_EDITOR_ROW_HEIGHT, total, |ui, range| {
            for row_index in range
            {
                let Some(&index) = editor.filtered.get(row_index) else {
                    continue;
                };
                let row = editor
                    .loaded
                    .as_ref()
                    .and_then(|loaded| loaded.rows.get(index))
                    .cloned();
                if let Some(row) = row
                {
                    save_editor_row(ui, &row, &mut editor.edits);
                }
            }
        });
}

fn save_editor_refilter(editor: &mut SaveEditorState, signature: &str)
{
    let needle = editor.search.trim().to_lowercase();
    let block_filter = editor.block_filter;
    let mut filtered = Vec::new();
    if let Some(loaded) = editor.loaded.as_ref()
    {
        for (index, row) in loaded.rows.iter().enumerate()
        {
            if let Some(block) = block_filter
                && row.block != block
            {
                continue;
            }
            if !needle.is_empty() && !row.address.to_lowercase().contains(&needle)
            {
                continue;
            }
            filtered.push(index);
        }
    }
    editor.filtered = filtered;
    editor.filter_signature = signature.to_string();
}

fn save_editor_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
)
{
    ui.horizontal(|ui| {
        ui.add_sized(
            [SAVE_EDITOR_ADDRESS_WIDTH, SAVE_EDITOR_ROW_HEIGHT],
            egui::Label::new(egui::RichText::new(&row.address).monospace()).truncate(),
        );
        let effective = edits
            .get(&row.address)
            .cloned()
            .unwrap_or_else(|| row.value.clone());
        match row.kind
        {
            FieldKind::Bool =>
            {
                let mut flag = effective == "true" || effective == "1";
                if ui.checkbox(&mut flag, "").changed()
                {
                    save_editor_stage_value(edits, row, &flag.to_string());
                }
            }
            FieldKind::U8 | FieldKind::U16 | FieldKind::U32 =>
            {
                save_editor_unsigned_row(ui, row, edits, &effective);
            }
            FieldKind::I32 =>
            {
                save_editor_signed_row(ui, row, edits, &effective);
            }
            FieldKind::F32 | FieldKind::Text =>
            {
                save_editor_text_row(ui, row, edits, effective);
            }
        }
        if edits.contains_key(&row.address)
        {
            if ui.small_button("reset").clicked()
            {
                edits.remove(&row.address);
            }
            ui.label(egui::RichText::new(&row.value).weak());
        }
    });
}

fn save_editor_unsigned_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    effective: &str,
)
{
    let max = match row.kind
    {
        FieldKind::U8 => u64::from(u8::MAX),
        FieldKind::U16 => u64::from(u16::MAX),
        _ => u64::from(u32::MAX),
    };
    let Ok(mut value) = effective.parse::<u64>() else {
        save_editor_text_row(ui, row, edits, effective.to_string());
        return;
    };
    let response = ui.add(
        egui::DragValue::new(&mut value)
            .range(0..=max)
            .speed(1.0),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &value.to_string());
    }
}

fn save_editor_signed_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    effective: &str,
)
{
    let Ok(mut value) = effective.parse::<i64>() else {
        save_editor_text_row(ui, row, edits, effective.to_string());
        return;
    };
    let response = ui.add(
        egui::DragValue::new(&mut value)
            .range(i64::from(i32::MIN)..=i64::from(i32::MAX))
            .speed(1.0),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &value.to_string());
    }
}

fn save_editor_text_row(
    ui: &mut egui::Ui,
    row: &SaveEditorRow,
    edits: &mut BTreeMap<String, String>,
    mut effective: String,
)
{
    let response = ui.add_sized(
        [SAVE_EDITOR_VALUE_WIDTH, ROW_HEIGHT],
        egui::TextEdit::singleline(&mut effective),
    );
    if response.changed()
    {
        save_editor_stage_value(edits, row, &effective);
    }
}

fn save_editor_stage_value(
    edits: &mut BTreeMap<String, String>,
    row: &SaveEditorRow,
    value: &str,
)
{
    if value == row.value
    {
        edits.remove(&row.address);
    }
    else
    {
        edits.insert(row.address.clone(), value.to_string());
    }
}
