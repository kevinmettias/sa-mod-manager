
impl SanAndreasModUi
{

    /// The right detail pane: a top tab strip over the secondary views. The mod
    /// list stays put in the centre; only this pane changes with the tab.
    pub(super) fn detail_panel(&mut self, ui: &mut egui::Ui)
    {
        if self.tab == UiTab::Health && self.doctor.is_none()
        {
            self.refresh_doctor();
        }
        if self.tab == UiTab::Health && self.update.status.is_none()
        {
            self.refresh_update_status();
        }
        if self.tab == UiTab::Health && !self.save_panel.sessions_checked
        {
            self.refresh_save_sessions();
        }
        if self.tab == UiTab::Saves && self.save_panel.policy.is_none()
        {
            self.refresh_saves();
        }
        if self.tab == UiTab::Run
            // condition-operand: allow: the chain is one yes-or-no question about the value it names; lifting it into a predicate would keep the identical chain with one more call between the reader and the answer
            && self
                .environment
                .as_ref()
                .map(|(profile, _)| profile != &self.selected_profile)
                .unwrap_or(true)
        {
            self.refresh_environment();
        }
        ui.add_space(UI_TINY_GAP);
        let adapter = discover_install_at(&self.game_root()).map(|install| install.adapter);
        // ModLoader is San Andreas-only; a persisted tab on another install
        // would render SA diagnostics against a GTA IV/Saints Row folder.
        let sa_runtime = adapter
            .map(|adapter| adapter.has_sa_runtime_mechanics())
            .unwrap_or(false);
        if self.tab == UiTab::ModLoader && !sa_runtime
        {
            self.tab = UiTab::Game;
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.tab, UiTab::Content, "Content");
            if sa_runtime
            {
                ui.selectable_value(&mut self.tab, UiTab::ModLoader, "ModLoader");
            }
            ui.selectable_value(&mut self.tab, UiTab::Import, "Import");
            ui.selectable_value(&mut self.tab, UiTab::Run, "Play");
            ui.selectable_value(&mut self.tab, UiTab::Mods, "Library");
            ui.selectable_value(&mut self.tab, UiTab::Telemetry, "Telemetry");
            ui.selectable_value(&mut self.tab, UiTab::Health, "Health");
            ui.selectable_value(&mut self.tab, UiTab::Saves, "Saves");
            ui.selectable_value(&mut self.tab, UiTab::Game, "Game");
            ui.selectable_value(&mut self.tab, UiTab::Home, "Overview");
        });
        ui.separator();
        // Content and Library manage their own scrolling; wrap the rest so they
        // never overflow the pane.
        match self.tab
        {
            UiTab::Content => self.content_panel(ui),
            UiTab::Mods => self.mods_panel(ui),
            other => {
                egui::ScrollArea::vertical()
                    .id_salt("detail_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| match other {
                        UiTab::ModLoader => self.modloader_panel(ui),
                        UiTab::Import => self.import_panel(ui),
                        UiTab::Run => self.run_panel(ui),
                        UiTab::Telemetry => self.telemetry_panel(ui),
                        UiTab::Health => self.health_panel(ui),
                        UiTab::Saves => self.saves_panel(ui),
                        UiTab::Game => self.game_panel(ui),
                        // Overview, plus the retired Profiles tab, land here.
                        _ => self.home_panel(ui),
                    });
            }
        }
    }
}

