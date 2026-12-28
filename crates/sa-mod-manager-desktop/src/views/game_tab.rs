//! The page of the games: every one on this computer, and below that the open one with its
//! folder, its variants, where its mods go and how Steam starts it.

use eframe::egui;
use std::path::Path;
use crate::views::switch::switch_line;
use super::cards::{CARD_GAP, overline};
use super::chips::badge;
use super::compact_text::as_sentence;
use super::icons::{Icon, Weight, labeled_button};
use super::page_columns::{PageColumn, page_columns};
use super::paths::path_fact;
use super::page_parts::{ListLine, card_group, fact_line, fold_card, page_head, picker, titled_card, told, text_field};
use super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{load_instances, MEDIUM_FIELD_WIDTH, WIDE_FIELD_WIDTH, collect_dependency_status};
use crate::game::GameContext;
use crate::theme::colors;

impl ManagerWindow
{
    /// The shelf of the games, and what a package says of the open one.
    pub(crate) fn game_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        page_head(ui, "Games", "Every supported game on this computer. A click opens one", |ui| {
            if labeled_button(ui, Icon::Reload, "Look again", Weight::Plain).on_hover_text("Look for games in your Steam libraries, and read their saves again").clicked()
            {
                self.shelf.read_again();
            }
        });
        self.games_shelf(ui);
        let context = GameContext::resolve(&self.game_root());
        if context.install.is_none()
        {
            titled_card(ui, Icon::Warning, "No game is open", |ui| {
                let reason = context.ambiguity_error().map_or_else(|| return "No game that a package knows is in the chosen folder.".to_string(), |err| return err.to_string());
                ui.add(egui::Label::new(egui::RichText::new(reason).color(colors(ui).warning)).wrap());
                told(ui, "Click one of the games above, or choose the folder of another in the bar at the top.");
            });
            return;
        }
        overline(ui, "The open game");
        page_columns(ui, self, [
            PageColumn::new(1.0, |window, ui| {
                window.install_card(ui, &context);
                card_group(ui, "About this game", |ui| window.about_game(ui, &context));
            }),
            PageColumn::new(1.0, |window, ui| {
                card_group(ui, "Connections", |ui| {
                    window.steam_prompt_card(ui);
                    window.vortex_card(ui);
                });
            }),
        ]);
    }

    fn about_game(&mut self, ui: &mut egui::Ui, context: &GameContext)
    {
        titled_card(ui, Icon::Folder, "Where mods go", |ui| {
            for line in context.placement_rules()
            {
                ui.horizontal_top(|ui| {
                    ui.label(crate::theme::muted(ui, "•"));
                    ui.add(egui::Label::new(line).wrap());
                });
            }
        });
        self.tool_package_card(ui, context);
        if !context.dependency_specs().is_empty()
        {
            fold_card(Icon::Import, "Dependencies", "What the game needs for its mods to work").show(ui, |ui| self.needed_programs(ui));
        }
    }

    /// The install that is open, with the ways it can be started.
    fn install_card(&mut self, ui: &mut egui::Ui, context: &GameContext)
    {
        let Some(install) = context.install.as_ref() else
        {
            return;
        };
        titled_card(ui, Icon::Game, &install.display_name, |ui| {
            path_fact(ui, "Folder", Path::new(&install.root));
            for evidence in &install.evidence
            {
                let (name, value) = evidence.split_once(": ").unwrap_or(("recognized by", evidence));
                let name = as_sentence(name);
                let name = name.trim_end_matches('.');
                if Path::new(value).is_absolute()
                {
                    path_fact(ui, name, Path::new(value));
                }
                else
                {
                    fact_line(ui, name, value);
                }
            }
            fact_line(ui, "Package", install.adapter.as_str());
            let is_known = load_instances().iter().any(|known| return known.id == install.id);
            // Games from Steam are found by themselves.
            let is_from_steam = self.shelf.games().iter().any(|game| return game.asks_before.is_some() && game.root == Path::new(&install.root));
            let hint = "It is not in a Steam library, so it is only found again when its folder is remembered";
            if !is_known && !is_from_steam && labeled_button(ui, Icon::Pin, "Keep it on the shelf", Weight::Plain).on_hover_text(hint).clicked()
            {
                self.register_current_install();
                self.shelf.read_again();
            }
        });
        for variant in &install.variants
        {
            let state = match (self.inputs.variant.is_empty(), self.inputs.variant == variant.id)
            {
                (true, _) => "Used unless another one is chosen",
                (false, true) => "Chosen for the next launch",
                (false, false) => "Can be chosen for a profile",
            };
            let key = format!("variant {}", variant.id);
            fold_card(Icon::Play, &variant.display_name, state).keyed(&key).show(ui, |ui| {
                let strategies = &variant.strategies;
                for (name, value) in [
                    ("Id", variant.id.clone()),
                    ("Programs", variant.executables.join(", ")),
                    ("Placement", strategies.placement.to_string()),
                    ("Deployment", strategies.deployment.to_string()),
                    ("Load order", strategies.load_order.to_string()),
                    ("Conflicts", strategies.conflict.to_string()),
                    ("Launch", strategies.launch.to_string()),
                    ("Saves", strategies.saves.to_string()),
                    ("Bootstrap", strategies.bootstrap.to_string()),
                    ("Episodes", variant.episodes.join(", ")),
                ]
                {
                    if !value.is_empty()
                    {
                        fact_line(ui, name, &value);
                    }
                }
                if labeled_button(ui, Icon::Plus, "Profile for this variant", Weight::Plain)
                    .on_hover_text(
                        "Create a profile bound to this launch variant; the name comes from the New \
                         profile box, or the variant id, with a suffix when taken",
                    )
                    .clicked()
                {
                    self.create_profile_for_variant(&variant.id);
                }
            });
        }
    }

    /// Whether Steam opens the manager's choice, for how many of the games, and the way to
    /// change that.
    fn steam_prompt_card(&mut self, ui: &mut egui::Ui)
    {
        let answers: Vec<bool> = self.shelf.games().iter().filter_map(|game| return game.asks_before).collect();
        let asking = answers.iter().filter(|asks| return **asks).count();
        titled_card(ui, Icon::Play, "Ask when Steam starts a game", |ui| {
            if !answers.is_empty()
            {
                let (color, text) = match asking
                {
                    0 => (colors(ui).muted, "Off".to_string()),
                    all if all == answers.len() => (colors(ui).done, format!("On for all {all} games from Steam")),
                    some => (colors(ui).warning, format!("On for {some} of {} games from Steam", answers.len())),
                };
                ui.horizontal(|ui| badge(ui, &text, color));
            }
            told(
                ui,
                "Each time a supported game is started from Steam, a small window offers to play the active profile, \
                 to play without mods, or to open the manager. Close Steam before you change this. Steam's own settings are backed up first.",
            );
            ui.horizontal_wrapped(|ui| {
                let is_known = !answers.is_empty();
                if !is_known || asking < answers.len()
                {
                    let button = labeled_button(ui, Icon::Check, "Turn on for all Steam games", Weight::Plain);
                    if button.on_hover_text("Writes the launch option for every supported game Steam knows about").clicked()
                    {
                        self.install_steam_launch_prompt();
                        self.shelf.read_again();
                    }
                }
                if !is_known || asking > 0
                {
                    let button = labeled_button(ui, Icon::Remove, "Turn off", Weight::Plain);
                    if button.on_hover_text("Puts back the launch options from before").clicked()
                    {
                        self.remove_steam_launch_prompt();
                        self.shelf.read_again();
                    }
                }
            });
            if let Some(summary) = &self.summaries.steam_intercept
            {
                told(ui, summary);
            }
        });
    }

    fn vortex_card(&mut self, ui: &mut egui::Ui)
    {
        titled_card(ui, Icon::Import, "Downloads of Vortex", |ui| {
            told(
                ui,
                "Copies this game's archives from %APPDATA%\\Vortex\\downloads into the library. Vortex keeps its own. \
                 Name, version and Nexus id come from the name of each file.",
            );
            if labeled_button(ui, Icon::Import, "Import Vortex downloads", Weight::Plain)
                .on_hover_text("Runs in the background; already-imported archives are skipped")
                .clicked()
            {
                self.import_vortex_downloads_now(ui.ctx());
            }
        });
    }

    /// A package for the game's own archive tool, for games that have one.
    fn tool_package_card(&mut self, ui: &mut egui::Ui, context: &GameContext)
    {
        let Some(format) = context.tool_package().filter(|_| return context.has_tool_package_export()) else
        {
            return;
        };
        fold_card(Icon::Export, &format.label(), "Hands the files of a mod to the tool that edits the game's archives").show(ui, |ui| {
            told(ui, &format!(
                "Edits inside the game's archives stay manual: build a package, apply it in {}, then re-import \
                 loose results if the manager should track them.",
                format.tool
            ));
            let mod_ids: Vec<String> = self
                .state
                .mods
                .iter()
                .map(|item| item.config.id.clone())
                .collect();
            ui.horizontal(|ui| {
                ui.label("Mod");
                picker("tool_package_mod")
                    .selected_text(if self.inputs.tool_package.mod_id.is_empty() {
                        "(pick a mod)"
                    } else {
                        self.inputs.tool_package.mod_id.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for id in &mod_ids
                        {
                            ui.selectable_value(
                                &mut self.inputs.tool_package.mod_id,
                                id.clone(),
                                id,
                            );
                        }
                    });
                ui.label("Archive");
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.tool_package.archive),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Destination");
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.tool_package.destination)
                        .hint_text("folder inside the archive (blank = archive root)"),
                );
                if ui
                    .button(format!("Export .{}…", format.extension))
                    .on_hover_text(format!(
                        "Writes {} under .sa-mod-manager/{}/",
                        format.written_entries().collect::<Vec<_>>().join(", "),
                        format.extension
                    ))
                    .clicked()
                {
                    self.export_tool_package_from_ui();
                }
                switch_line(ui, &mut self.inputs.tool_package.all_files, "Include all files")
                    .on_hover_text(
                        "Package every file, not only recognized content extensions (needed for \
                         some configs and text files)",
                    );
            });
        });
    }

    fn needed_programs(&self, ui: &mut egui::Ui)
    {
        let colors = colors(ui);
        for status in collect_dependency_status(&self.game_root())
        {
            let (icon, color) = match (status.found, status.optional)
            {
                (true, _) => (Icon::Check, colors.done),
                (false, true) => (Icon::Minus, colors.faint),
                (false, false) => (Icon::Warning, colors.warning),
            };
            let about = match (status.found, status.optional)
            {
                (true, _) => "Present",
                (false, true) => "Missing, and the game works without it",
                (false, false) => "Missing",
            };
            ListLine { icon, color, title: &status.name, told: about, is_chosen: false }.show(ui, |_| {});
        }
    }
}
