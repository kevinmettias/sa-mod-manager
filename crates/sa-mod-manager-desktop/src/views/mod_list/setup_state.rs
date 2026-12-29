//! What the game has to load mods with, and what its loaders and scripts said
//! at the last scan.

use eframe::egui::{self, Color32};
use super::super::super::window::ManagerWindow;
use super::super::super::state::{InfrastructureItem, UiTab};
use super::super::cards::overline;
use super::super::hint::{Explained, Hint};
use super::super::hints;
use super::super::icons::{ICON_SIDE, Icon};
use super::super::scan_findings::{issues_of_scripts, warnings_in_words};
use super::{GameInstall, RuntimeCapability};
use crate::theme::{self, colors};

/// One line about a loader, the scripts or the game's folder.
struct Finding
{
    /// Nothing is wrong, or there is nothing to say yet.
    is_quiet: bool,
    text: String,
    hint: &'static Hint,
}

impl Finding
{
    fn quiet(text: String, hint: &'static Hint) -> Self
    {
        return Self { is_quiet: true, text, hint };
    }

    fn warning(text: String, hint: &'static Hint) -> Self
    {
        return Self { is_quiet: false, text, hint };
    }

    /// Draw the line. Returns whether what it warns of is to be shown.
    fn show(&self, ui: &mut egui::Ui) -> bool
    {
        if self.is_quiet
        {
            ui.label(theme::muted(ui, &self.text)).explained(self.hint.named(&self.text));
            return false;
        }
        let text = egui::RichText::new(&self.text).color(colors(ui).warning);
        return ui.selectable_label(false, text).explained(self.hint.named(&self.text)).clicked();
    }
}

impl ManagerWindow
{
    /// How much of what the game needs is there, and whether all of it is.
    pub(in crate::views) fn setup_in_words(&self) -> (String, bool)
    {
        let items = &self.state.infrastructure;
        let there = items.iter().filter(|item| return item.present || self.comes_with_a_run(&item.label)).count();
        if there == items.len()
        {
            return ("Game setup".to_string(), true);
        }
        return (format!("Game setup {there} of {}", items.len()), false);
    }

    /// Whether this is in the game folder while somebody plays, because a mod brings it:
    /// then nothing is missing. The health check has found that out.
    pub(in crate::views) fn comes_with_a_run(&self, label: &str) -> bool
    {
        let mut facts = self.doctor.iter().flat_map(|report| return &report.findings).filter_map(|finding| return finding.fact.as_ref());
        return facts.any(|fact| {
            let is_named = fact.label == "Comes with a run" && fact.value.split(", ").any(|name| return name == label);
            return is_named || (fact.label == label && fact.value == "comes with a run");
        });
    }

    pub(super) fn setup_state(&mut self, ui: &mut egui::Ui)
    {
        let context = crate::game::GameContext::resolve(&self.game_root());
        ui.columns_const(|[left, right]| {
            overline(left, &hints::mods::SETUP_THERE);
            if let Some(err) = context.ambiguity_error()
            {
                left.colored_label(left.visuals().warn_fg_color, err.to_string());
            }
            else
            {
                match context.install.as_ref()
                {
                    Some(install) if !context.has_declared_runtimes() => described_game(left, install),
                    _ => setup_lines(left, &self.state.infrastructure, |label| return self.comes_with_a_run(label)),
                }
            }
            overline(right, &hints::mods::LAST_SCAN);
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
            None => Finding::quiet(format!("{loader_name}: not read yet"), &hints::mods::LOADER_FOUND),
            Some(log) if log.is_clean() => Finding::quiet(format!("{loader_name}: its last run was clean"), &hints::mods::LOADER_FOUND),
            Some(log) => Finding::warning(format!("{loader_name}: {}", warnings_in_words(log)), &hints::mods::LOADER_FOUND),
        };
        if loader.show(ui)
        {
            self.tab = UiTab::Loader;
        }

        let script_name = categories.for_capability(RuntimeCapability::ScriptInventory).map_or_else(|| return "Scripts".to_string(), |category| return category.label());
        let scripts = match &self.script_diagnostics
        {
            None => Finding::quiet(format!("{script_name}: not read yet"), &hints::mods::SCRIPTS_FOUND),
            Some(found) if found.is_empty() => Finding::quiet(format!("{script_name}: nothing is wrong"), &hints::mods::SCRIPTS_FOUND),
            Some(found) =>
            {
                let count = issues_of_scripts(found);
                Finding::warning(format!("{script_name}: {count} to look at"), &hints::mods::SCRIPTS_FOUND)
            }
        };
        if scripts.show(ui)
        {
            self.show_script_issues();
        }

        // Only a scan tells which files of the game's folder belong to nobody.
        if self.content.index.is_none()
        {
            return;
        }
        let stray = self.overwrite_files.len();
        let stray = if stray == 0
        {
            Finding::quiet("Every file in the game's folder is known".to_string(), &hints::mods::STRAY_FOUND)
        }
        else
        {
            Finding::warning(format!("{stray} files belong to no mod"), &hints::mods::STRAY_FOUND)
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
    ui.label(&install.display_name).explained(hints::mods::GAME_FOUND.named(&install.display_name));
    for variant in &install.variants
    {
        let name = format!("{} ({})", variant.display_name, variant.id);
        ui.label(theme::muted(ui, &name)).explained(hints::mods::GAME_VARIANT.named(&name));
    }
}

/// One line for each program and loader. Its hint is where it belongs.
fn setup_lines(ui: &mut egui::Ui, items: &[InfrastructureItem], comes_with_a_run: impl Fn(&str) -> bool)
{
    if items.is_empty()
    {
        ui.label(theme::muted(ui, "Choose the game's folder to see what is there."));
        return;
    }
    for item in items
    {
        let is_brought = !item.present && comes_with_a_run(&item.label);
        let (icon, color): (Icon, Color32) = if item.present || is_brought { (Icon::Check, colors(ui).done) } else { (Icon::Close, colors(ui).warning) };
        let line = ui.horizontal(|ui| {
            let mut words = icon.show(ui, ICON_SIDE * 0.85, color) | ui.label(&item.label);
            if !item.present
            {
                words |= ui.label(theme::muted(ui, if is_brought { "comes with a run" } else { "not there" }));
            }
            return words;
        });
        let place = item.path.display();
        let now = match (item.present, is_brought)
        {
            (true, _) => format!("It is there: {place}"),
            (false, true) => format!("A mod of this profile puts it at {place} for as long as you play"),
            (false, false) => format!("Missing. It belongs at {place}"),
        };
        (line.inner | line.response).explained(hints::mods::SETUP_LINE.named(&item.label).now(now));
    }
}
