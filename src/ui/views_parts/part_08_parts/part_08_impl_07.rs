
impl SanAndreasModUi
{

    fn mod_details_roots_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(item) = self.state.mods.iter().find(|item| item.config.id == id) else {
            ui.label("Mod not found in the library.");
            return;
        };
        ui.monospace(format!("package: {}", item.config.package.display()));
        if let Some(source_root) = &item.config.source_root
        {
            ui.monospace(format!("library: {}", source_root.display()));
        }
        mod_details_option_groups(ui, &item.config.available_options);
        mod_details_readme_order(ui, &item.config.readme_order);
        Self::mod_details_screenshots(ui, item);
        let compose_targets = self
            .mod_info
            .as_ref()
            .map(|details| details.compose_targets.clone())
            .unwrap_or_default();
        Self::mod_details_compose_targets(
            ui,
            &item.config.id,
            &self.selected_profile,
            &compose_targets,
        );
        ui.separator();
        if item.config.install_roots.is_empty()
        {
            ui.label("No install roots detected for this mod.");
            return;
        }
        egui::Grid::new("mod_info_roots")
            .striped(true)
            .num_columns(CONTENT_GRID_COLUMNS)
            .min_col_width(LOG_PREVIEW_GRID_MIN_COL_WIDTH)
            .show(ui, |ui| {
                ui.strong("Source");
                ui.strong("Target");
                ui.strong("Kind");
                ui.strong("On");
                ui.end_row();
                for root in &item.config.install_roots
                {
                    ui.monospace(&root.source);
                    ui.monospace(&root.target);
                    ui.label(&root.kind);
                    ui.label(if root.enabled { "yes" } else { "no" });
                    ui.end_row();
                }
            });
    }
}

