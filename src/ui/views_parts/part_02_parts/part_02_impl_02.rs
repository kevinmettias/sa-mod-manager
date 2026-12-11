
impl SanAndreasModUi
{

    /// ModLoader last-run log health and CLEO health, from the last content scan.
    /// Each issue line is clickable and jumps to its viewer in the Content tab.
    fn diagnostics_summary(&mut self, ui: &mut egui::Ui)
    {
        // Snapshot counts first so the borrow on `self.*` is released before a
        // click mutates `self.tab`/`self.content.category`.
        let modloader = self
            .modloader_log
            .as_ref()
            .map(|log| (log.is_clean(), log.errors.len(), log.warnings.len()));
        let cleo = self.cleo_diagnostics.as_ref().map(|diag| {
            (
                diag.is_empty(),
                diag.blacklisted_plugins.len()
                    + diag.fxt_conflicts.len()
                    + diag.script_issues.len(),
            )
        });
        let warn = ui.visuals().warn_fg_color;

        let modloader_jump = match modloader {
            None => {
                ui.weak("ModLoader: run Analyze");
                false
            }
            Some((true, _, _)) => {
                ui.weak("ModLoader: clean last run");
                false
            }
            Some((false, errors, warnings)) => ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!("ModLoader: {errors} err · {warnings} warn"))
                        .color(warn),
                )
                .on_hover_text("Open the ModLoader viewer")
                .clicked(),
        };
        if modloader_jump
        {
            self.content.category = Some(ContentCategory::ModLoader);
            self.tab = UiTab::Content;
        }

        let cleo_jump = match cleo {
            None => {
                ui.weak("CLEO: run Analyze");
                false
            }
            Some((true, _)) => {
                ui.weak("CLEO: healthy");
                false
            }
            Some((false, count)) => ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!(
                        "CLEO: {count} issue{}",
                        if count == 1 { "" } else { "s" }
                    ))
                    .color(warn),
                )
                .on_hover_text("Open the CLEO viewer")
                .clicked(),
        };
        if cleo_jump
        {
            self.content.category = Some(ContentCategory::Cleo);
            self.tab = UiTab::Content;
        }

        // Overwrite (unmanaged game-folder files) — only meaningful after a scan.
        if self.content.index.is_some()
        {
            let unmanaged = self.overwrite_files.len();
            if unmanaged == 0
            {
                ui.weak("Unmanaged: none");
            } else if ui
                .selectable_label(
                    false,
                    egui::RichText::new(format!("Unmanaged: {unmanaged} files")).color(warn),
                )
                .on_hover_text("Game-folder files no enabled mod owns — see the Play tab")
                .clicked()
            {
                self.tab = UiTab::Run;
            }
        }
    }
}

