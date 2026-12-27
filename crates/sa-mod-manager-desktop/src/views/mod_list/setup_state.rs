//! What the game has to load mods with, and what its loaders and scripts said
//! at the last scan.

use eframe::egui::{self, Color32};
use super::super::super::window::ManagerWindow;
use super::super::super::state::{InfrastructureItem, UiTab};
use super::super::cards::overline;
use super::super::icons::{ICON_SIDE, Icon};
use super::{GameInstall, RuntimeCapability};
use crate::theme::{self, colors};

/// One line about a loader, the scripts or the game's folder.
struct Finding
{
    /// Nothing is wrong, or there is nothing to say yet.
    is_quiet: bool,
    text: String,
    hint: String,
}

impl Finding
{
    fn quiet(text: String) -> Self
    {
        return Self { is_quiet: true, text, hint: String::new() };
    }

    /// Draw the line. Returns whether what it warns of is to be shown.
    fn show(&self, ui: &mut egui::Ui) -> bool
    {
        if self.is_quiet
        {
            ui.label(theme::muted(ui, &self.text));
            return false;
        }
        let text = egui::RichText::new(&self.text).color(colors(ui).warning);
        return ui.selectable_label(false, text).on_hover_text(&self.hint).clicked();
    }
}

impl ManagerWindow
{
    /// How much of what the game needs is there, and whether all of it is.
    pub(in crate::views) fn setup_in_words(&self) -> (String, bool)
    {
        let items = &self.state.infrastructure;
        let there = items.iter().filter(|item| return item.present).count();
        if there == items.len()
        {
            return ("Game setup".to_string(), true);
        }
        return (format!("Game setup {there} of {}", items.len()), false);
    }

    pub(super) fn setup_state(&mut self, ui: &mut egui::Ui)
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        ui.columns_const(|[left, right]| {
            overline(left, "Game setup");
            if let Some(err) = context.ambiguity_error()
            {
                left.colored_label(left.visuals().warn_fg_color, err.to_string());
            }
            else
            {
                match context.install.as_ref()
                {
                    Some(install) if !context.has_declared_runtimes() => described_game(left, install),
                    _ => setup_lines(left, &self.state.infrastructure),
                }
            }
            overline(right, "Last scan");
            self.findings(right);
        });
    }

    /// What the last scan of the content found. A line that warns opens the
    /// page that shows more.
    fn findings(&mut self, ui: &mut egui::Ui)
    {
        let categories = self.content_categories();
        let loader_name = categories.loader_folders().label().to_string();
        let loader = match &self.loader_log
        {
            None => Finding::quiet(format!("{loader_name}: not read yet, run Analyze")),
            Some(log) if log.is_clean() => Finding::quiet(format!("{loader_name}: its last run was clean")),
            Some(log) => Finding {
                is_quiet: false,
                text: format!("{loader_name}: {} errors, {} warnings", log.errors.len(), log.warnings.len()),
                hint: format!("Show what {loader_name} wrote"),
            },
        };
        if loader.show(ui) && let Some(category) = categories.for_capability(RuntimeCapability::FolderPriorities)
        {
            self.content.category = Some(category);
            self.tab = UiTab::Content;
        }

        let script_category = categories.for_capability(RuntimeCapability::ScriptInventory);
        let script_name = script_category.as_ref().map_or_else(|| return "Scripts".to_string(), |category| return category.label());
        let scripts = match &self.script_diagnostics
        {
            None => Finding::quiet(format!("{script_name}: not read yet, run Analyze")),
            Some(found) if found.is_empty() => Finding::quiet(format!("{script_name}: nothing is wrong")),
            Some(found) =>
            {
                let count = found.blacklisted_plugins.len().saturating_add(found.fxt_conflicts.len()).saturating_add(found.script_issues.len());
                Finding { is_quiet: false, text: format!("{script_name}: {count} to look at"), hint: format!("Show what is wrong with {script_name}") }
            }
        };
        if scripts.show(ui) && let Some(category) = script_category
        {
            self.content.category = Some(category);
            self.tab = UiTab::Content;
        }

        // Only a scan tells which files of the game's folder belong to nobody.
        if self.content.index.is_none()
        {
            return;
        }
        let stray = self.overwrite_files.len();
        let stray = if stray == 0
        {
            Finding::quiet("Every file in the game's folder is known".to_string())
        }
        else
        {
            let hint = "Files in the game's folder that no mod brought. The Play page lists them".to_string();
            Finding { is_quiet: false, text: format!("{stray} files belong to no mod"), hint }
        };
        if stray.show(ui)
        {
            self.tab = UiTab::Run;
        }
    }
}

/// A game whose package declares no loader to look for.
fn described_game(ui: &mut egui::Ui, install: &GameInstall)
{
    ui.label(&install.display_name);
    for variant in &install.variants
    {
        ui.label(theme::muted(ui, format!("{} ({})", variant.display_name, variant.id)));
    }
}

/// One line for each program and loader. Its hint is where it belongs.
fn setup_lines(ui: &mut egui::Ui, items: &[InfrastructureItem])
{
    if items.is_empty()
    {
        ui.label(theme::muted(ui, "Choose the game's folder to see what is there."));
        return;
    }
    for item in items
    {
        let (icon, color): (Icon, Color32) = if item.present { (Icon::Check, colors(ui).done) } else { (Icon::Close, colors(ui).warning) };
        let line = ui.horizontal(|ui| {
            icon.show(ui, ICON_SIDE * 0.85, color);
            ui.label(&item.label);
            if !item.present
            {
                ui.label(theme::muted(ui, "not there"));
            }
        });
        line.response.on_hover_text(item.path.display().to_string());
    }
}
