
impl SanAndreasModUi
{

    fn dependency_row_ui(&mut self, ui: &mut egui::Ui, status: &DependencyStatus)
    {
        let state = if status.found { "present" } else { "missing" };
        let label = format!(
            "[{state}] {}{}",
            status.name,
            if status.optional { " (optional)" } else { "" }
        );
        ui.monospace(label);
        if status.found
        {
            return;
        }
        if !status.has_source
        {
            ui.weak("no fetch source configured in the dependency catalog");
            return;
        }
        let confirming = self.pending_fetch.as_deref() == Some(status.id.as_str());
        let label = if confirming { "Confirm fetch" } else { "Fetch" };
        if ui
            .button(label)
            .on_hover_text("Downloads only after a second click; HTTPS and SHA-256 verified")
            .clicked()
        {
            self.confirm_dependency_fetch(
                status,
                if confirming
                {
                    FetchConfirmation::Download
                }
                else
                {
                    FetchConfirmation::Arm
                },
            );
        }
    }
}

