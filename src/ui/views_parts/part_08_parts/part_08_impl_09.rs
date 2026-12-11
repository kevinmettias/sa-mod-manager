
impl SanAndreasModUi
{

    /// Provider buttons for one shared target: "apply <mod>" per provider and a
    /// clear button when a decision is recorded. Returns the provider clicked
    /// and whether the decision was cleared.
    fn mod_details_step_choice_row(
        ui: &mut egui::Ui,
        target: &ManualStepTarget,
    ) -> StepChoice
    {
        // Only a target several mods write can have a choice; a
        // single-provider row is information, not a conflict.
        if target.providers.len() < MIN_PROVIDERS
        {
            return StepChoice { provider: None, cleared: false };
        }
        let mut provider_clicked: Option<String> = None;
        let mut clear_clicked = false;
        ui.horizontal(|ui| {
            for provider in &target.providers
            {
                let chosen = target
                    .chosen
                    .as_deref()
                    .map(|current| current.eq_ignore_ascii_case(provider))
                    .unwrap_or(false);
                let label = if chosen { format!("✓ {provider}") } else { format!("apply {provider}") };
                let clicked = ui.small_button(label).clicked();
                if clicked
                {
                    provider_clicked = Some(provider.clone());
                }
            }
            if target.chosen.is_some()
            {
                let clicked = ui.small_button("clear").clicked();
                if clicked
                {
                    clear_clicked = true;
                }
            }
        });
        return StepChoice { provider: provider_clicked, cleared: clear_clicked };
    }
}

