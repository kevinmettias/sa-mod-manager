
impl SanAndreasModUi
{

    /// The "clear" control for a row that already has a recorded decision.
    fn clear_choice_button(
        ui: &mut egui::Ui,
        target: &str,
        decision: ChoiceDecision,
        clear: &mut Option<String>,
    )
    {
        if !decision.is_recorded()
        {
            return;
        }
        let clicked = ui.small_button("clear").clicked();
        if clicked
        {
            *clear = Some(target.to_string());
        }
    }
}

