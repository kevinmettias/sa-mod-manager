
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
        for line in placement_rules(install.adapter)
        {
            ui.label(format!("• {line}"));
        }

        if matches!(
            install.adapter,
            GameAdapterId::GtaIv | GameAdapterId::GtaV
        )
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
                    .selected_text(if self.inputs.oiv_mod_id.is_empty() {
                        "(pick a mod)"
                    } else {
                        self.inputs.oiv_mod_id.as_str()
                    })
                    .show_ui(ui, |ui| {
                        for id in &mod_ids
                        {
                            ui.selectable_value(
                                &mut self.inputs.oiv_mod_id,
                                id.clone(),
                                id,
                            );
                        }
                    });
                ui.label("Archive");
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.oiv_archive),
                );
            });
            ui.horizontal(|ui| {
                ui.label("Destination");
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.oiv_destination)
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
                ui.checkbox(&mut self.inputs.oiv_all_files, "Include all files")
                    .on_hover_text(
                        "Package every file, not only recognized content extensions (needed for \
                         some configs and text files)",
                    );
            });
        }

        if install.adapter == GameAdapterId::GtaSa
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

/// What the manager does with content for each adapter. The strings mirror
/// `docs/gta-semantics.md`; the strategies themselves are in `src/game.rs`.
fn placement_rules(adapter: GameAdapterId) -> &'static [&'static str]
{
    return match adapter
    {
        GameAdapterId::GtaSa => &[
            "Mod Loader content goes to modloader/<priority>_<mod>.",
            "CLEO scripts and their text/modules live under CLEO/.",
            "Root ASI and proxy DLLs are bootstrap actions and are never auto-applied.",
            "gta3.img edits are written through Mod Loader mirrors.",
        ],
        GameAdapterId::GtaIv => &[
            "ASI/plugins go to plugins/; scripts go to scripts/.",
            "Packages carrying update/, common/, pc/, platform/, TLAD/, TBoGT/, EFLC/ keep that tree.",
            "Proxy DLLs (dinput8, d3d9/vulkan) stay at the game root.",
            "RPF/IMG packages are gated for review; edit them with OpenIV, then import loose results.",
        ],
        GameAdapterId::GtaV => &[
            "ASI plugins and ScriptHookV loaders stay at the game root (ScriptHookV loads .asi there).",
            "ScriptHookVDotNet scripts (.net.dll) go to scripts/.",
            "Packages carrying update/, common/, platform/, x64/, mods/, lml/ keep that tree.",
            "RPF/DLC edits (update.rpf, dlcpacks) are gated for review; build a .oiv scaffold and apply it in OpenIV.",
        ],
        GameAdapterId::SaintsRow2 | GameAdapterId::SaintsRow3 | GameAdapterId::SaintsRow3Remastered => &[
            "Loose files are copied to the game root with a journal and backup.",
            "Packages carrying Mods/, packfiles/ or cache/ keep that tree (SR2 Juiced mods, SR3 archives, Remastered cache archives).",
            "VPP/xdelta/Juiced archive edits are not automated; a .vpp_pc replacement is gated for review and copied wholesale only after approval.",
        ],
    };
}
