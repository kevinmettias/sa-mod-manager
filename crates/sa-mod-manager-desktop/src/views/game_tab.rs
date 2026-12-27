//! The Game tab: the selected install, its variants, placement rules and known installs.

use eframe::egui;
use std::path::Path;
use crate::views::switch::switch_line;
use super::cards::CARD_GAP;
use super::chips::badge;
use super::compact_text::as_sentence;
use super::icons::{Icon, Weight, icon_button, labeled_button};
use super::page_columns::{PageColumn, page_columns};
use super::paths::path_fact;
use super::page_parts::{ListLine, card_group, fact_line, fold_card, page_head, picker, titled_card, told, text_field};
use super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{load_instances, mark_instance_used, MEDIUM_FIELD_WIDTH, WIDE_FIELD_WIDTH, collect_dependency_status};
use crate::game::GameContext;
use crate::theme::colors;

impl ManagerWindow
{
    /// Descriptor-driven Game page: the selected install, its variants, the
    /// placement rules currently in force, and known installs to switch to.
    pub(crate) fn game_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.spacing_mut().item_spacing.y = CARD_GAP;
        page_head(ui, "Game", "Where the game is, how it is started, and where mods go", |_| {});
        let context = GameContext::resolve(&self.game_root());
        if context.install.is_none()
        {
            self.known_installs(ui);
            titled_card(ui, Icon::Warning, "No game found", |ui| {
                let reason = context.ambiguity_error().map_or_else(|| return "No game that a package knows is in the chosen folder.".to_string(), |err| return err.to_string());
                ui.add(egui::Label::new(egui::RichText::new(reason).color(colors(ui).warning)).wrap());
                told(ui, "Choose the install folder in the bar at the top, or record installs with `games --register`.");
            });
            return;
        }
        page_columns(ui, self, [
            PageColumn::new(1.0, |window, ui| {
                window.known_installs(ui);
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

    /// The installs the manager knows, to switch to one of them.
    fn known_installs(&mut self, ui: &mut egui::Ui)
    {
        let instances = load_instances();
        if instances.is_empty()
        {
            return;
        }
        let current_root = self.inputs.game_root.trim().to_string();
        let mut forget: Option<String> = None;
        let mut chosen = None;
        titled_card(ui, Icon::Library, "Known installs", |ui| {
            for instance in &instances
            {
                let is_chosen = instance.root == current_root;
                let color = if is_chosen { colors(ui).accent } else { colors(ui).muted };
                let line = ListLine { icon: Icon::Game, color, title: &instance.display_name, told: &instance.root, is_chosen };
                let response = line.show(ui, |ui| {
                    if icon_button(ui, Icon::Remove, "Forget it: only the note about it goes, never a file of the game").clicked()
                    {
                        forget = Some(instance.id.clone());
                    }
                    if is_chosen
                    {
                        badge(ui, "Open now", color);
                    }
                    else if labeled_button(ui, Icon::ChevronRight, "Open", Weight::Plain).clicked()
                    {
                        chosen = Some(instance.clone());
                    }
                });
                response.on_hover_text(&instance.root);
            }
        });
        if let Some(instance) = chosen
        {
            self.inputs.game_root = instance.root.clone();
            self.inputs.variant.clear();
            // Keep the registry's last-used install in step with the
            // UI, so a later CLI invocation resolves the same root.
            mark_instance_used(&instance.id);
            self.refresh();
        }
        if let Some(id) = forget
        {
            self.forget_instance(&id);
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
            let hint = "Keep this folder in the list of known installs, to switch to it with one click";
            if !is_known && labeled_button(ui, Icon::Pin, "Remember this install", Weight::Plain).on_hover_text(hint).clicked()
            {
                self.register_current_install();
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

    fn steam_prompt_card(&mut self, ui: &mut egui::Ui)
    {
        titled_card(ui, Icon::Play, "Ask when Steam starts a game", |ui| {
            told(
                ui,
                "Each time a supported game is started from Steam, a small window offers to play the active profile, \
                 to play without mods, or to open the manager. Close Steam before installing it. Steam's own settings are backed up first.",
            );
            ui.horizontal_wrapped(|ui| {
                if labeled_button(ui, Icon::Check, "Install for all Steam games", Weight::Plain)
                    .on_hover_text("Writes the launch option for every supported install Steam knows about")
                    .clicked()
                {
                    self.install_steam_launch_prompt();
                }
                if labeled_button(ui, Icon::Search, "Check status", Weight::Plain)
                    .on_hover_text("Show how many supported apps currently point at the prompt")
                    .clicked()
                {
                    self.check_steam_launch_prompt();
                }
                if labeled_button(ui, Icon::Remove, "Remove", Weight::Plain)
                    .on_hover_text("Restore the launch options recorded before installation")
                    .clicked()
                {
                    self.remove_steam_launch_prompt();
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
