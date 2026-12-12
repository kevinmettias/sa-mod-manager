
impl SanAndreasModUi
{

    /// The left filters column (MO2's Categories/filters pane): narrows the mod
    /// list by status, text, category, and conflicts, and hosts the content scan.
    pub(super) fn filters_panel(&mut self, ui: &mut egui::Ui)
    {
        ui.add_space(UI_SMALL_GAP);
        ui.strong("Game Setup");
        let install = discover_install_at(&self.game_root());
        match &install
        {
            Some(install) if !install.adapter.has_sa_runtime_mechanics() => {
                game_descriptor_summary(ui, install);
            }
            _ => game_setup_summary(ui, &self.state.infrastructure),
        }
        ui.separator();
        ui.strong("Filters");
        ui.separator();

        ui.label("Status");
        ui.selectable_value(&mut self.filters.mod_status, ModStatusFilter::All, "All");
        ui.selectable_value(
            &mut self.filters.mod_status,
            ModStatusFilter::Enabled,
            "Enabled",
        );
        ui.selectable_value(
            &mut self.filters.mod_status,
            ModStatusFilter::Disabled,
            "Disabled",
        );
        ui.separator();

        ui.label("Search");
        ui.add(
            egui::TextEdit::singleline(&mut self.filters.mod_text)
                .hint_text("name, author, summary or id")
                .desired_width(f32::INFINITY),
        );
        if ui
            .small_button("Refresh names & thumbnails")
            .on_hover_text(
                "Re-read each package's metadata/readme and cache a thumbnail; confirmed \
                 Nexus/GitHub sources are refreshed too",
            )
            .clicked()
        {
            self.refresh_all_display_metadata(ui.ctx());
        }
        ui.separator();

        ui.horizontal(|ui| {
            ui.label("Category");
            if ui.small_button("clear").clicked()
            {
                self.filters.mod_category = None;
            }
        });
        if ui
            .selectable_label(self.filters.mod_category.is_none(), "All categories")
            .clicked()
        {
            self.filters.mod_category = None;
        }
        for category in ContentCategory::all()
        {
            let selected = self.filters.mod_category == Some(category);
            if ui.selectable_label(selected, category.label()).clicked()
            {
                self.filters.mod_category = Some(category);
            }
        }
        ui.separator();

        // User-assigned categories (from mod annotations), if any exist.
        let user_categories: std::collections::BTreeSet<String> = self
            .mod_meta
            .values()
            .flat_map(|meta| meta.categories.iter().cloned())
            .collect();
        if !user_categories.is_empty()
        {
            ui.horizontal(|ui| {
                ui.label("My categories");
                if ui.small_button("clear").clicked()
                {
                    self.filters.mod_user_category = None;
                }
            });
            if ui
                .selectable_label(self.filters.mod_user_category.is_none(), "Any")
                .clicked()
            {
                self.filters.mod_user_category = None;
            }
            for category in &user_categories
            {
                let selected = self.filters.mod_user_category.as_deref() == Some(category.as_str());
                if ui.selectable_label(selected, category).clicked()
                {
                    self.filters.mod_user_category = Some(category.clone());
                }
            }
            ui.separator();
        }

        let scanned = self.content.index.is_some();
        ui.add_enabled_ui(scanned, |ui| {
            ui.checkbox(&mut self.filters.mod_conflicts, "Conflicts only")
                .on_hover_text("Mods that overwrite or are overwritten (needs a content scan)");
        });
        if ui
            .button("Analyze content")
            .on_hover_text("Scan enabled mods for content flags and conflicts")
            .clicked()
        {
            self.rescan_content();
        }
        ui.horizontal(|ui| {
            if ui
                .button("Check updates")
                .on_hover_text("Query each mod's confirmed update source and refresh the badges")
                .clicked()
            {
                self.check_updates_now(ui.ctx());
            }
            let updates_ready = self
                .content
                .updates
                .as_ref()
                .map(|badges| !badges.is_empty())
                .unwrap_or(false);
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            if ui
                .add_enabled(
                    updates_ready && !self.is_busy(),
                    egui::Button::new("Update all"),
                )
                .on_hover_text("Review a plan for every available update, then apply it")
                .on_disabled_hover_text(
                    "Run Check updates first; a background task is running",
                )
                .clicked()
            {
                self.plan_update_all();
            }
        });
        match &self.content.index
        {
            Some(index) => {
                let conflicts = index.conflict_count();
                if conflicts == 0
                {
                    ui.weak("no conflicts");
                }
                else
                {
                    let warn = ui.visuals().warn_fg_color;
                    ui.colored_label(warn, format!("{conflicts} conflicts"));
                }
            }
            None => {
                ui.weak("not analyzed");
            }
        }
        // condition-shape: allow: the operands enumerate the cases this branch accepts; the enumeration itself is the definition of that set, and a predicate name would only restate the list below it
        if !scanned && (self.filters.mod_category.is_some() || self.filters.mod_conflicts)
        {
            ui.weak("category/conflict filters need Analyze");
        }

        ui.separator();
        ui.strong("Diagnostics");
        self.diagnostics_summary(ui);
    }
}

