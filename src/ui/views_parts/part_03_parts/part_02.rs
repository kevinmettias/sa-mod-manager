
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
        const COMPARE_PANEL_MIN_PROFILES: usize = 2;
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
