//! The left filters column: mod-list filters, game setup status and scan diagnostics.

use eframe::egui;
use super::super::san_andreas_mod_ui::{
    ModStatusFilter, SanAndreasModUi,
};
use super::super::state::UiTab;
use super::{UI_SMALL_GAP, discover_install_at, ContentCategory, ContentViewerKind, GameInstall, RUNNING_STATUS_RED, RUNNING_STATUS_GREEN, RUNNING_STATUS_BLUE};

impl SanAndreasModUi
{

    /// The left filters column (MO2's Categories/filters pane): narrows the mod
    /// list by status, text, category, and conflicts, and hosts the content scan.
    pub(in crate::ui) fn filters_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(UI_SMALL_GAP);
        ui.strong("Game Setup");
        let context = crate::game::GameContext::resolve(&self.game_root());
        if let Some(err) = context.ambiguity_error()
        {
            ui.colored_label(ui.visuals().warn_fg_color, err.to_string());
        }
        else
        {
            let install = context.install.as_ref();
            let has_sa_runtime = if install.is_some()
            {
                context.has_modloader_runtime()
            }
            else
            {
                false
            };
            match install
            {
                Some(install) if !has_sa_runtime => {
                    game_descriptor_summary(ui, install);
                }
                Some(_) => game_setup_summary(ui, &self.state.infrastructure),
                None =>
                {
                    if let Some(external) = context.external_install()
                    {
                        game_external_summary(ui, &external);
                    }
                    else
                    {
                        game_setup_summary(ui, &self.state.infrastructure);
                    }
                }
            }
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
            let selected = self.filters.mod_category.as_ref() == Some(&category);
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
    pub(super) fn diagnostics_summary(&mut self, ui: &mut egui::Ui)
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
                diag.blacklisted_plugins
                    .len()
                    .saturating_add(diag.fxt_conflicts.len())
                    .saturating_add(diag.script_issues.len()),
            )
        });
        let warn = ui.visuals().warn_fg_color;
        let loader_category = ContentCategory::for_viewer(ContentViewerKind::LoaderFolders);
        let loader_label = loader_category
            .as_ref()
            .map(|category| return category.label())
            .unwrap_or_else(|| return "Loader".to_string());
        let script_category = ContentCategory::for_viewer(ContentViewerKind::ScriptCompanions);
        let script_label = script_category
            .as_ref()
            .map(|category| return category.label())
            .unwrap_or_else(|| return "Scripts".to_string());

        let modloader_jump = match modloader {
            None => {
                ui.weak(format!("{loader_label}: run Analyze"));
                false
            }
            Some((true, _, _)) => {
                ui.weak(format!("{loader_label}: clean last run"));
                false
            }
            Some((false, errors, warnings)) => ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!("{loader_label}: {errors} err · {warnings} warn"))
                        .color(warn),
                )
                .on_hover_text(format!("Open the {loader_label} viewer"))
                .clicked(),
        };
        if modloader_jump && let Some(category) = loader_category
        {
            self.content.category = Some(category);
            self.tab = UiTab::Content;
        }

        let cleo_jump = match cleo {
            None => {
                ui.weak(format!("{script_label}: run Analyze"));
                false
            }
            Some((true, _)) => {
                ui.weak(format!("{script_label}: healthy"));
                false
            }
            Some((false, count)) => ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!(
                        "{script_label}: {count} issue{}",
                        if count == 1 { "" } else { "s" }
                    ))
                    .color(warn),
                )
                .on_hover_text(format!("Open the {script_label} viewer"))
                .clicked(),
        };
        if cleo_jump && let Some(category) = script_category
        {
            self.content.category = Some(category);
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

/// A compact descriptor for non-SA installs, whose layout is not the
/// ModLoader/CLEO/ASI set the SA infrastructure list checks.
pub(super) fn game_descriptor_summary(ui: &mut egui::Ui, install: &GameInstall)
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

pub(super) fn game_external_summary(ui: &mut egui::Ui, install: &crate::game::ExternalInstall)
{
    ui.label(&install.display_name);
    ui.weak(format!("game: {}", install.game));
    for variant in &install.variants
    {
        ui.weak(format!("{} ({})", variant.display_name, variant.id));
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
    }
}

/// A compact install-status list for the left panel: one ✓/✗ line per detected
/// component (executable, ModLoader, CLEO, ASI), hovering shows the full path.
/// Fits the narrow column, unlike the wide `infrastructure_grid`.
pub(super) fn game_setup_summary(ui: &mut egui::Ui, infrastructure: &[super::super::state::InfrastructureItem])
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
