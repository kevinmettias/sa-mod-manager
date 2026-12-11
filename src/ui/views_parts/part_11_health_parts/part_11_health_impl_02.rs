
impl SanAndreasModUi
{

    /// The SA dependency catalog's present/missing rows.
    fn dependency_catalog_panel(&mut self, ui: &mut egui::Ui)
    {
        let is_sa = discover_install_at(&self.game_root())
            .map(|install| install.adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if !is_sa
        {
            ui.weak("The dependency catalog covers GTA SA only.");
            return;
        }
        for status in collect_dependency_status(&self.game_root())
        {
            self.dependency_row_ui(ui, &status);
        }
    }
}

