
impl SanAndreasModUi
{

    /// One "Use N" button per provider for a file load order cannot decide;
    /// hovering names the full mod id. Returns the clicked choice.
    fn provider_choice_row(
        ui: &mut egui::Ui,
        target: &str,
        providers: &[String],
        choice: &mut Option<(String, String)>,
    )
    {
        ui.horizontal(|ui| {
            for (index, provider) in providers.iter().enumerate()
            {
                let clicked = ui
                    .small_button(format!("Use {}", index + 1))
                    .on_hover_text(provider)
                    .clicked();
                if clicked
                {
                    *choice = Some((target.to_string(), provider.clone()));
                }
            }
        });
    }
}

