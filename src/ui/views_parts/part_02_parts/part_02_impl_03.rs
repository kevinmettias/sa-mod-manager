
impl SanAndreasModUi
{

    /// The centre pane — the always-visible mod list (load order) with its profile
    /// settings and per-profile root overrides. This is the heart of the window.
    pub(super) fn mods_center_panel(&mut self, ui: &mut egui::Ui)
    {
        let entries = selected_profile_entries(&self.state, &self.selected_profile);
        let enabled = entries.iter().filter(|entry| entry.enabled).count();
        ui.add_space(UI_SMALL_GAP);
        ui.horizontal(|ui| {
            ui.heading(format!("Mods — {}", self.profile_label(&self.selected_profile)));
            ui.label(format!("{enabled}/{} enabled", entries.len()));
        });
        egui::CollapsingHeader::new("Profile settings")
            .id_salt("profile_settings")
            .show(ui, |ui| {
                self.profile_management_panel(ui);
                self.profile_compare_panel(ui);
                self.profile_launch_args_panel(ui);
            });
        ui.separator();
        if entries.is_empty()
        {
            ui.label("No mods in this profile.");
            ui.horizontal(|ui| {
                if ui.button("Import a mod").clicked()
                {
                    self.tab = UiTab::Import;
                }
            });
            return;
        }
        ui.horizontal(|ui| {
            if ui
                .button("ï¼‹ Separator")
                .on_hover_text("Add a labeled group divider at the top; move it with ▲/▼")
                .clicked()
            {
                self.add_separator(0);
            }
            if ui
                .button("Solve load order")
                .on_hover_text(
                    "Apply ordering rules (catalog priority_above and each mod's priority_above) and write the result to this profile",
                )
                .clicked()
            {
                self.solve_load_order();
            }
        });
        self.conflict_pair_panel(ui);
        let visible = self.compute_visible_mods(&entries);
        self.profile_mod_order_list(ui, &entries, visible.as_ref());
        self.profile_root_overrides_panel(ui, &entries);
    }
}

