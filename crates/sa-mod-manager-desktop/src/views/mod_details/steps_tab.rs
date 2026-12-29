//! What the user does by hand for a mod: files that a tool of its own puts into
//! the game, and which mod's to use where several write the same file.

use eframe::egui;
use super::super::super::state::ModConfigItem;
use super::super::super::window::ManagerWindow;
use super::super::chips::{Chip, badge};
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::{Icon, Weight, labeled_button};
use super::super::page_parts::{ListLine, list_lines, titled_card, told};
use super::ManualStepTarget;
use super::super::compact_text::as_sentence;
use crate::theme::{self, colors};

/// The reason stands below the name, not below the mark.
const REASON_INDENT: f32 = 32.0;

/// Fewer mods than this leave nothing to choose.
const LEAST_TO_CHOOSE: usize = 2;

enum Ask
{
    Choose { target: String, provider: String },
    Forget(String),
    UseOrder,
}

impl ManagerWindow
{
    pub(super) fn mod_details_steps_tab(&mut self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let id = item.config.id.as_str();
        if item.config.manual_payloads.is_empty()
        {
            titled_card(ui, Icon::Check, &hints::mods::NOTHING_TO_DO, |ui| told(ui, "The manager puts all of this mod into the game by itself."));
            return;
        }
        self.steps_card(ui, item);
        if item.config.manual_payloads.iter().all(|step| return kind_without_tool(&step.tool).is_some())
        {
            // Only a package for a tool says which files it writes.
            return;
        }
        let Some(details) = &self.mod_info else
        {
            return;
        };
        let mut is_read = false;
        let mut asked = None;
        titled_card(ui, Icon::Game, &hints::mods::WHAT_THEY_WRITE, |ui| match &details.step_targets
        {
            None =>
            {
                told(ui, "The packages for the tools say which files of the game they write. Reading them shows where two mods write the same one.");
                is_read = labeled_button(ui, Icon::Reload, "Read them", Weight::Plain).explained(&hints::mods::READ_THEM).clicked();
            }
            Some(targets) if targets.is_empty() => told(ui, "None of them says which file it writes."),
            Some(targets) => asked = written_files(ui, targets, id),
        });
        if is_read
        {
            self.load_step_targets(id);
        }
        match asked
        {
            Some(Ask::Choose { target, provider }) => self.choose_step_provider(&target, &provider, id),
            Some(Ask::Forget(target)) => self.clear_step_provider(&target, id),
            Some(Ask::UseOrder) => self.suggest_step_defaults(id),
            None =>
            {}
        }
    }

    fn steps_card(&self, ui: &mut egui::Ui, item: &ModConfigItem)
    {
        let peers = self.mod_info.as_ref().map(|details| return &details.manual_step_peers);
        let warning = colors(ui).warning;
        titled_card(ui, Icon::Edit, &hints::mods::STEPS_BY_HAND, |ui| {
            told(ui, "The manager does not copy these files. Each line says what to do with it.");
            list_lines(ui, |ui| {
                for step in &item.config.manual_payloads
                {
                    let name = step.path.rsplit('/').next().unwrap_or(&step.path);
                    let about = what_to_do(&step.tool);
                    let line = ListLine { icon: Icon::Edit, color: colors(ui).accent, title: name, told: &about, is_chosen: false };
                    let others: Vec<&str> = peers
                        .and_then(|peers| return peers.get(&step.path.to_ascii_lowercase()))
                        .into_iter()
                        .flatten()
                        .map(String::as_str)
                        .filter(|other| return *other != item.config.id)
                        .collect();
                    let mut is_at_badge = false;
                    let response = line.show(ui, |ui| {
                        if let Some(group) = &step.choice_group
                        {
                            let one = badge(ui, "Choose one", warning).explained(hints::mods::CHOOSE_ONE.now(format!("For {group}")));
                            is_at_badge |= one.contains_pointer();
                        }
                        if !others.is_empty()
                        {
                            let shared = badge(ui, "Shared", warning).explained(hints::mods::ONLY_ONCE.now(format!("Also in {}", others.join(", "))));
                            is_at_badge |= shared.contains_pointer();
                        }
                    });
                    // A badge speaks for itself, and two hints at once would hide each other.
                    if !is_at_badge
                    {
                        let evidence = step.readme_evidence.as_ref().map(|evidence| return format!("\n{evidence}")).unwrap_or_default();
                        response.explained(hints::mods::STEP_LINE.named(name).now(format!("{}{evidence}", step.path)));
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(REASON_INDENT);
                        ui.add(egui::Label::new(theme::muted(ui, as_sentence(&step.reason))).wrap());
                    });
                }
            });
        });
    }
}

/// What a step asks for.
fn what_to_do(tool: &str) -> String
{
    return kind_without_tool(tool).map_or_else(|| return format!("Open it with {tool}"), str::to_string);
}

/// Most steps name a tool. The others name a kind of file that needs none.
fn kind_without_tool(tool: &str) -> Option<&'static str>
{
    return match tool
    {
        "game executable" => Some("The game's own program"),
        "game saves" => Some("Saved games"),
        "uninstall" => Some("Only for removing the mod"),
        "manual placement" => Some("Put it in its place yourself"),
        _ => None,
    };
}

/// The files that the tools write, and which mod's is used where several do.
fn written_files(ui: &mut egui::Ui, targets: &[ManualStepTarget], id: &str) -> Option<Ask>
{
    let mut asked = None;
    let is_open = |target: &&ManualStepTarget| return target.providers.len() >= LEAST_TO_CHOOSE && target.chosen.is_none();
    let open = targets.iter().filter(is_open).count();
    if open > 0
    {
        if labeled_button(ui, Icon::Check, "Choose by the order of the mods", Weight::Plain).explained(&hints::mods::USE_ORDER).clicked()
        {
            asked = Some(Ask::UseOrder);
        }
    }
    for target in targets
    {
        ui.add(egui::Label::new(egui::RichText::new(&target.target).monospace()).truncate()).explained(hints::mods::WRITTEN_FILE.now(&target.target));
        if target.providers.len() < LEAST_TO_CHOOSE
        {
            continue;
        }
        ui.horizontal_wrapped(|ui| {
            for provider in &target.providers
            {
                let is_used = target.chosen.as_ref().is_some_and(|chosen| return chosen.eq_ignore_ascii_case(provider));
                let name = if provider == id { "This mod" } else { provider.as_str() };
                let now = if is_used { "Its version is chosen" } else { "" };
                if Chip::new(name, is_used).show(ui).explained(hints::mods::WRITTEN_BY.named(name).now(now)).clicked()
                {
                    // A second click takes the choice back.
                    asked = Some(if is_used
                    {
                        Ask::Forget(target.target.clone())
                    }
                    else
                    {
                        Ask::Choose { target: target.target.clone(), provider: provider.clone() }
                    });
                }
            }
        });
    }
    return asked;
}

#[cfg(test)]
mod tests
{
    use super::*;

    #[test]
    fn only_a_tool_is_something_to_open_a_file_with()
    {
        assert_eq!(what_to_do("OpenIV"), "Open it with OpenIV");
        for kind in ["game executable", "game saves", "uninstall", "manual placement"]
        {
            assert!(!what_to_do(kind).contains(kind), "{kind} is not the name of a tool");
        }
    }
}
