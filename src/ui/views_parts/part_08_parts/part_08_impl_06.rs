
impl SanAndreasModUi
{

    /// Inline evidence for one conflicted file: the keyed lines this mod sets
    /// that the winner overrides, capped so a large token table cannot flood
    /// the tab while it stays readable at a glance. Returns the line whose
    /// "Take mine" button was clicked as `(target, line text, section)`.
    fn mod_details_conflict_preview(
        ui: &mut egui::Ui,
        target: &str,
        differences: &[ProviderDifference],
    ) -> Option<(String, String, Option<String>)>
    {
        ui.separator();
        ui.strong(format!("This mod's values in {target}"));
        let mut take: Option<(String, String, Option<String>)> = None;
        let mut shown = 0;
        for difference in differences
        {
            for pair in pair_lines_by_key(&difference.winner_lines, &difference.loser_lines)
            {
                let (Some(winner), Some(loser)) = (&pair.winner, &pair.loser) else {
                    continue;
                };
                if shown == MOD_CONFLICT_PREVIEW_PAIRS
                {
                    ui.weak(format!(
                        "capped at {MOD_CONFLICT_PREVIEW_PAIRS} lines; `conflicts --diff` shows the rest"
                    ));
                    return take;
                }
                let key = key_value_of_line(&loser.text)
                    .map(|(key, _)| key)
                    .unwrap_or_else(|| loser.text.trim().to_string());
                let label = match &loser.section
                {
                    Some(section) => format!("[{section}] {key}"),
                    None => key,
                };
                ui.horizontal(|ui| {
                    let take_clicked = ui
                        .small_button("Take mine")
                        .on_hover_text(
                            "Keep this line's value as a profile patch applied after all copies",
                        )
                        .clicked();
                    if take_clicked
                    {
                        take = Some((
                            target.to_string(),
                            loser.text.clone(),
                            loser.section.clone(),
                        ));
                    }
                    ui.monospace(format!(
                        "override `{label}`: winner L{} {} / mine L{} {}",
                        winner.line, winner.text, loser.line, loser.text
                    ));
                });
                shown += 1;
            }
        }
        if shown == 0
        {
            let identical = !differences.is_empty()
                && differences
                    .iter()
                    .all(|difference| difference.comparison == "identical");
            if identical
            {
                ui.weak(
                    "This mod's copy is byte-identical to the winner — nothing is overridden to keep.",
                );
            }
            else
            {
                ui.weak(
                    "No keyed line differs on both sides for this mod; `conflicts --diff` shows one-sided and comment/ordering differences.",
                );
            }
        }
        return take;
    }
}

