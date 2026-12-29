//! The page of the games: every one on this computer, and below that the open one with its
//! folder, its variants, where its mods go and how Steam starts it.

use eframe::egui;
use std::path::Path;
use crate::views::switch::switch_line;
use super::cards::{CARD_GAP, overline};
use super::chips::badge;
use super::compact_text::as_sentence;
use super::hint::Explained;
use super::hints;
use super::icons::{Icon, Weight, labeled_button};
use super::page_columns::{PageColumn, page_columns};
use super::paths::path_fact;
use super::page_parts::{ListLine, card_group, fact_line, fold_card, page_head, picker, titled_card, told_line, text_field};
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
        page_head(ui, &hints::games::GAMES, "Every supported game on this computer. A click opens one", |ui| {
            if labeled_button(ui, Icon::Reload, "Look again", Weight::Plain).explained(&hints::games::GAMES_LOOK_AGAIN).clicked()
            {
                self.shelf.read_again();
            }
        });
        self.games_shelf(ui);
        let context = GameContext::resolve(&self.game_root());
        if context.install.is_none()
        {
            titled_card(ui, Icon::Warning, &hints::games::NO_GAME_OPEN, |ui| {
                let reason = context.ambiguity_error().map_or_else(|| return "No game that a package knows is in the chosen folder.".to_string(), |err| return err.to_string());
                let words = egui::RichText::new(reason).color(colors(ui).warning);
                ui.add(egui::Label::new(words).wrap()).explained(&hints::games::NO_GAME_OPEN);
                let advice = told_line(ui, "Click one of the games above, or choose the folder of another in the bar at the top.");
                advice.explained(&hints::games::NO_GAME_OPEN);
            });
            return;
        }
        overline(ui, &hints::games::THE_OPEN_GAME);
        page_columns(ui, self, [
            PageColumn::new(1.0, |window, ui| {
                window.install_card(ui, &context);
                card_group(ui, &hints::games::ABOUT_THIS_GAME, |ui| window.about_game(ui, &context));
            }),
            PageColumn::new(1.0, |window, ui| {
                card_group(ui, &hints::games::CONNECTIONS, |ui| {
                    window.steam_prompt_card(ui);
                    window.vortex_card(ui);
                });
            }),
        ]);
    }

    fn about_game(&mut self, ui: &mut egui::Ui, context: &GameContext)
    {
        titled_card(ui, Icon::Folder, &hints::games::WHERE_MODS_GO, |ui| {
            for line in context.placement_rules()
            {
                ui.horizontal_top(|ui| {
                    let point = ui.label(crate::theme::muted(ui, "•"));
                    let words = ui.add(egui::Label::new(line).wrap());
                    point.union(words).explained(&hints::games::PLACEMENT_RULE);
                });
            }
        });
        self.tool_package_card(ui, context);
        if !context.dependency_specs().is_empty()
        {
            fold_card(Icon::Import, &hints::games::DEPENDENCIES, "What the game needs for its mods to work").show(ui, |ui| self.needed_programs(ui));
        }
    }

    /// The install that is open, with the ways it can be started.
    fn install_card(&mut self, ui: &mut egui::Ui, context: &GameContext)
    {
        let Some(install) = context.install.as_ref() else
        {
            return;
        };
        titled_card(ui, Icon::Game, hints::games::INSTALL.named(install.display_name.as_str()), |ui| {
            path_fact(ui, &hints::games::INSTALL_FOLDER, Path::new(&install.root));
            for evidence in &install.evidence
            {
                let (name, value) = evidence.split_once(": ").unwrap_or(("recognized by", evidence));
                let hint = if name == "executable" { &hints::games::INSTALL_PROGRAM } else { &hints::games::INSTALL_SIGN };
                let name = as_sentence(name);
                let name = hint.named(name.trim_end_matches('.'));
                if Path::new(value).is_absolute()
                {
                    path_fact(ui, name, Path::new(value));
                }
                else
                {
                    fact_line(ui, name, value);
                }
            }
            fact_line(ui, &hints::games::INSTALL_PACKAGE, install.adapter.as_str());
            let is_known = load_instances().iter().any(|known| return known.id == install.id);
            // Games from Steam are found by themselves.
            let is_from_steam = self.shelf.games().iter().any(|game| return game.asks_before.is_some() && game.root == Path::new(&install.root));
            if !is_known && !is_from_steam && labeled_button(ui, Icon::Pin, "Keep it on the shelf", Weight::Plain).explained(&hints::games::KEEP_ON_SHELF).clicked()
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
            fold_card(Icon::Play, hints::games::GAME_VARIANT.named(variant.display_name.as_str()), state).keyed(&key).show(ui, |ui| {
                let strategies = &variant.strategies;
                for (hint, value) in [
                    (&hints::games::VARIANT_ID, variant.id.clone()),
                    (&hints::games::VARIANT_PROGRAMS, variant.executables.join(", ")),
                    (&hints::games::VARIANT_PLACEMENT, strategies.placement.to_string()),
                    (&hints::games::VARIANT_DEPLOYMENT, strategies.deployment.to_string()),
                    (&hints::games::VARIANT_LOAD_ORDER, strategies.load_order.to_string()),
                    (&hints::games::VARIANT_CONFLICTS, strategies.conflict.to_string()),
                    (&hints::games::VARIANT_LAUNCH, strategies.launch.to_string()),
                    (&hints::games::VARIANT_SAVES, strategies.saves.to_string()),
                    (&hints::games::VARIANT_BOOTSTRAP, strategies.bootstrap.to_string()),
                    (&hints::games::VARIANT_EPISODES, variant.episodes.join(", ")),
                ]
                {
                    if !value.is_empty()
                    {
                        fact_line(ui, hint, &value);
                    }
                }
                if labeled_button(ui, Icon::Plus, "Profile for this variant", Weight::Plain).explained(&hints::games::VARIANT_PROFILE).clicked()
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
        titled_card(ui, Icon::Play, &hints::games::ASK_AT_STEAM, |ui| {
            if !answers.is_empty()
            {
                let (color, text) = match asking
                {
                    0 => (colors(ui).muted, "Off".to_string()),
                    all if all == answers.len() => (colors(ui).done, format!("On for all {all} games from Steam")),
                    some => (colors(ui).warning, format!("On for {some} of {} games from Steam", answers.len())),
                };
                ui.horizontal(|ui| badge(ui, &text, color).explained(hints::games::ASK_STATE.named(text.as_str())));
            }
            told_line(
                ui,
                "Each time a supported game is started from Steam, a small window offers to play the active profile, \
                 to play without mods, or to open the manager. Close Steam before you change this. Steam's own settings are backed up first.",
            )
            .explained(&hints::games::ASK_AT_STEAM);
            ui.horizontal_wrapped(|ui| {
                let is_known = !answers.is_empty();
                if !is_known || asking < answers.len()
                {
                    let button = labeled_button(ui, Icon::Check, "Turn on for all Steam games", Weight::Plain);
                    if button.explained(&hints::games::ASK_ON).clicked()
                    {
                        self.install_steam_launch_prompt();
                        self.shelf.read_again();
                    }
                }
                if !is_known || asking > 0
                {
                    let button = labeled_button(ui, Icon::Remove, "Turn off", Weight::Plain);
                    if button.explained(&hints::games::ASK_OFF).clicked()
                    {
                        self.remove_steam_launch_prompt();
                        self.shelf.read_again();
                    }
                }
            });
            if let Some(summary) = &self.summaries.steam_intercept
            {
                told_line(ui, summary).explained(&hints::games::ASK_RESULT);
            }
        });
    }

    fn vortex_card(&mut self, ui: &mut egui::Ui)
    {
        titled_card(ui, Icon::Import, &hints::games::VORTEX, |ui| {
            told_line(
                ui,
                "Copies this game's archives from %APPDATA%\\Vortex\\downloads into the library. Vortex keeps its own. \
                 Name, version and Nexus id come from the name of each file.",
            )
            .explained(&hints::games::VORTEX);
            let busy = if self.is_busy() { "The manager is busy with something else, and a click does nothing until that is done." } else { "" };
            let button = labeled_button(ui, Icon::Import, "Import Vortex downloads", Weight::Plain);
            if button.explained(hints::games::VORTEX_IMPORT.refused(busy)).clicked()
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
        fold_card(Icon::Export, hints::games::TOOL_PACKAGE.named(format.label()), "Hands the files of a mod to the tool that edits the game's archives").show(ui, |ui| {
            told_line(ui, &format!(
                "Edits inside the game's archives stay manual: build a package, apply it in {}, then re-import \
                 loose results if the manager should track them.",
                format.tool
            ))
            .explained(hints::games::TOOL_PACKAGE.named(format.label()));
            let mod_ids: Vec<String> = self
                .state
                .mods
                .iter()
                .map(|item| item.config.id.clone())
                .collect();
            ui.horizontal(|ui| {
                ui.label("Mod").explained(&hints::games::TOOL_MOD);
                let chosen = picker("tool_package_mod")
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
                            )
                            .explained(hints::games::TOOL_MOD_CHOICE.named(id));
                        }
                    });
                chosen.response.explained(&hints::games::TOOL_MOD);
                ui.label("Archive").explained(&hints::games::TOOL_ARCHIVE);
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.tool_package.archive),
                )
                .explained(&hints::games::TOOL_ARCHIVE);
            });
            ui.horizontal(|ui| {
                ui.label("Destination").explained(&hints::games::TOOL_DESTINATION);
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.tool_package.destination)
                        .hint_text("folder inside the archive (blank = archive root)"),
                )
                .explained(&hints::games::TOOL_DESTINATION);
                let export = format!("Export .{}…", format.extension);
                let written = format!(
                    "Writes {} under .sa-mod-manager/{}/",
                    format.written_entries().collect::<Vec<_>>().join(", "),
                    format.extension
                );
                if ui.button(export.as_str()).explained(hints::games::TOOL_EXPORT.named(export.as_str()).about(written)).clicked()
                {
                    self.export_tool_package_from_ui();
                }
                switch_line(ui, &mut self.inputs.tool_package.all_files, "Include all files")
                    .explained(&hints::games::TOOL_ALL_FILES);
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
            let line = ListLine { icon, color, title: &status.name, told: about, is_chosen: false }.show(ui, |_| {});
            line.explained(hints::games::NEEDED_PROGRAM.named(status.name.as_str()).about(status.notes.as_str()).now(about));
        }
    }
}
