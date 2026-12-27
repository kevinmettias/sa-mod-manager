//! The Game tab: the selected install, its variants, placement rules and known installs.

use eframe::egui;
use super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{load_instances, mark_instance_used, MEDIUM_FIELD_WIDTH, WIDE_FIELD_WIDTH, collect_dependency_status};

impl ManagerWindow
{
    /// Descriptor-driven Game page: the selected install, its variants, the
    /// placement rules currently in force, and known installs to switch to.
    pub(crate) fn game_panel(&mut self, ui: &mut egui::Ui)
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

        let context = crate::game::GameContext::resolve(&self.game_root());
        let Some(install) = context.install.as_ref() else {
            if let Some(err) = context.ambiguity_error()
            {
                ui.colored_label(ui.visuals().warn_fg_color, err.to_string());
                return;
            }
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
        let context = crate::game::GameContext::resolve(&self.game_root());
        for line in context.placement_rules()
        {
            ui.label(format!("• {line}"));
        }

        if let Some(format) = context.tool_package().filter(|_| return context.has_tool_package_export())
        {
            ui.separator();
            ui.strong(format.label());
            ui.label(format!(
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
                egui::ComboBox::from_id_salt("tool_package_mod")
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
                    egui::TextEdit::singleline(&mut self.inputs.tool_package.archive),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Destination");
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.tool_package.destination)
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
                ui.checkbox(&mut self.inputs.tool_package.all_files, "Include all files")
                    .on_hover_text(
                        "Package every file, not only recognized content extensions (needed for \
                         some configs and text files)",
                    );
            });
        }

        if !crate::game::GameContext::resolve(&self.game_root()).dependency_specs().is_empty()
        {
            ui.separator();
            ui.collapsing("Dependencies", |ui| {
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
