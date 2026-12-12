
impl SanAndreasModUi
{

    pub(super) fn import_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.heading("Import Mod");
        ui.label("Review first, then import. Medium-confidence readme matches stay visible for human judgment.");
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .button("Discover installed game")
                .on_hover_text(
                    "List detected mod folders, bootstrap files and direct changes without copying",
                )
                .clicked()
            {
                self.refresh_adopt();
            }
            if self.adopt_report.is_some()
            {
                ui.label("Adopt view refreshed");
            }
        });
        if let Some(report) = &self.adopt_report
        {
            ui.collapsing(
                format!("Installed state: {} mod folder(s)", report.candidates.len()),
                |ui| {
                    for candidate in &report.candidates
                    {
                        let matched = candidate
                            .matched_mod
                            .as_deref()
                            .unwrap_or("unmatched");
                        ui.monospace(format!(
                            "{} -> {matched} ({:.0}%) {} files",
                            candidate.folder,
                            candidate.confidence * CONFIDENCE_PERCENT,
                            candidate.files
                        ));
                    }
                    ui.label(format!("Bootstrap entries: {}", report.bootstrap.len()));
                    ui.label(format!("Root ASIs: {}", report.root_asis.len()));
                    ui.label(format!("Direct candidates: {}", report.direct_changes.len()));
                },
            );
            ui.horizontal(|ui| {
                ui.label("Adopt profile name");
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    egui::TextEdit::singleline(&mut self.inputs.profiles.adopt)
                        .hint_text("adopted"),
                );
                ui.checkbox(&mut self.inputs.adopt_activate, "Activate");
                ui.checkbox(&mut self.inputs.adopt_merge, "Merge")
                    .on_hover_text(
                        "Add missing folders to the named profile instead of requiring a new one \
                         (the CLI's `adopt --merge`)",
                    );
                if ui
                    .button("Adopt as profile")
                    .on_hover_text(
                        "Create a profile from detected mod folders; unmatched folders become local packages that reference the live game folder",
                    )
                    .clicked()
                {
                    self.adopt_installed_state();
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Package or folder");
            let package_editor = egui::TextEdit::singleline(&mut self.inputs.import_path);
            let package_response =
                ui.add_sized([IMPORT_PATH_FIELD_WIDTH, ROW_HEIGHT], package_editor);
            if package_response.changed()
            {
                // Editing the path invalidates proposals from the last review, so
                // "Add to config" can never target a different package.
                self.clear_readme_review();
            }
            if ui
                .button("File…")
                .on_hover_text("Pick a .zip / .wrap / .7z / .rar package")
                .clicked()
            {
                self.browse_package_file();
            }
            if ui
                .button("Folder…")
                .on_hover_text("Pick an already-extracted mod folder")
                .clicked()
            {
                self.browse_package_folder();
            }
        });
        ui.label("Tip: you can also drag a package or your GTA folder onto this window.");
        ui.checkbox(
            &mut self.inputs.deep_inspect,
            "Deep inspect nested archives",
        )
        .on_hover_text("List archives inside the package and report their shapes (bounded by depth and size)");
        ui.horizontal(|ui| {
            ui.label("Password");
            ui.add_sized(
                [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                egui::TextEdit::singleline(&mut self.inputs.archive_password)
                    .password(true)
                    .hint_text("encrypted archive (7-Zip backend)"),
            );
            ui.weak("stays in memory only");
        });
        ui.checkbox(
            &mut self.inputs.include_all_options,
            "Include all detected option groups",
        )
        .on_hover_text("Import optional/language/settings folders too; leaves the choice recorded in mod.json");
        let idle = !self.is_busy();
        ui.horizontal(|ui| {
            if ui
                .add_enabled(idle, egui::Button::new("Review package"))
                .on_hover_text("List entries and readmes without writing anything")
                .on_disabled_hover_text("A background task is running")
                .clicked()
            {
                self.analyze_package(ui.ctx());
            }
            if ui
                .add_enabled(idle, egui::Button::new("Import to library"))
                .on_hover_text("Extract the package into the managed library")
                .clicked()
            {
                self.import_package(ui.ctx());
            }
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if self.reviewed_mod_config_path().is_some()
                // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
                && ui
                    .button("Approve review")
                    .on_hover_text(
                        "Set review=approved in this mod's mod.json so a direct/IMG/installer-shaped package can run",
                    )
                    .clicked()
            {
                self.approve_reviewed_mod();
            }
        });
        ui.separator();
        ui.label("Supported: folders, .zip, .wrap, .7z, .rar.");
        if self.summaries.analysis.is_none()
        {
            ui.label("Use Review package to inspect files, readmes, and proposed install roots before committing it to the library.");
        }
        self.readme_proposals_panel(ui);
    }
}

