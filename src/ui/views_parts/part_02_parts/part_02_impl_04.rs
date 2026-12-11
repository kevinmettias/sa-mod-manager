
impl SanAndreasModUi
{

    /// Winner/loser conflict pairs for the profile, with a button per pair that
    /// moves the losing mod after the winning one. Loaded on request (one
    /// content scan), never recomputed per frame.
    fn conflict_pair_panel(&mut self, ui: &mut egui::Ui)
    {
        let mut load = false;
        let mut prefer: Option<(String, String)> = None;
        let mut choose: Option<(String, String)> = None;
        let mut clear_choice: Option<String> = None;
        egui::CollapsingHeader::new("Conflict pairs (load order)")
            .id_salt("conflict_pair_panel")
            .default_open(false)
            .show(ui, |ui| {
                load = ui
                    .button("Show pairs")
                    .on_hover_text(
                        "Winner/loser pairs across shared files; moving the loser after the winner flips which copy lands (`conflicts --diff` shows what actually differs)",
                    )
                    .clicked();
                let Some(report) = self.conflict_report.as_ref() else {
                    return;
                };
                if report.steps.shared > 0
                {
                    ui.weak(format!(
                        "{} shared external-tool target(s): {} decided, {} undecided (steps are decided in the Steps tab)",
                        report.steps.shared, report.steps.decided, report.steps.undecided
                    ));
                }
                if !report.cross_kind.is_empty()
                {
                    ui.weak(format!(
                        "{} file(s) are copied and also written by an external-tool step (the step overwrites the copy; apply one)",
                        report.cross_kind.len()
                    ));
                    for collision in report.cross_kind.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                    {
                        let chosen = collision
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        ui.monospace(format!(
                            "  {} (copied: {}; step: {}){chosen}",
                            collision.target,
                            collision.copies.join(", "),
                            collision.steps.join(", ")
                        ));
                        Self::provider_choice_row(
                            ui,
                            &collision.target,
                            &collision.providers(),
                            &mut choose,
                        );
                        Self::clear_choice_button(
                            ui,
                            &collision.target,
                            if collision.chosen.is_some()
                            {
                                ChoiceDecision::Recorded
                            }
                            else
                            {
                                ChoiceDecision::Pending
                            },
                            &mut clear_choice,
                        );
                    }
                }
                if !report.bootstrap.is_empty()
                {
                    ui.weak(format!(
                        "{} runtime/bootstrap file(s) are provided by more than one mod (runs never copy them; install one provider)",
                        report.bootstrap.len()
                    ));
                    for collision in report.bootstrap.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                    {
                        let chosen = collision
                            .chosen
                            .as_deref()
                            .map(|chosen| format!(" [apply: {chosen}]"))
                            .unwrap_or_default();
                        ui.monospace(format!(
                            "  {} (providers: {}){chosen}",
                            collision.target,
                            collision.providers.join(", ")
                        ));
                        Self::provider_choice_row(
                            ui,
                            &collision.target,
                            &collision.providers,
                            &mut choose,
                        );
                        Self::clear_choice_button(
                            ui,
                            &collision.target,
                            if collision.chosen.is_some()
                            {
                                ChoiceDecision::Recorded
                            }
                            else
                            {
                                ChoiceDecision::Pending
                            },
                            &mut clear_choice,
                        );
                    }
                }
                let pairs = &report.pairs;
                if pairs.is_empty()
                {
                    ui.weak("No conflicting file pairs in this profile.");
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for pair in pairs.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                        {
                            ui.horizontal(|ui| {
                                let clicked = ui
                                    .small_button(format!("Prefer {}", pair.loser))
                                    .on_hover_text(
                                        "Move the losing mod after the winning one so its copies win the pair's shared files",
                                    )
                                    .clicked();
                                if clicked
                                {
                                    prefer = Some((pair.winner.clone(), pair.loser.clone()));
                                }
                                ui.monospace(format!(
                                    "{} lands over {} for {} shared file(s)",
                                    pair.winner, pair.loser, pair.files
                                ));
                            });
                        }
                        if pairs.len() > CONFLICT_PAIR_ROWS_SHOWN
                        {
                            ui.weak(format!(
                                "{} more pair(s); `conflicts --by-mod` lists all",
                                pairs.len() - CONFLICT_PAIR_ROWS_SHOWN
                            ));
                        }
                    });
            });
        if load
        {
            self.load_conflict_pairs();
        }
        if let Some((winner, loser)) = prefer
        {
            self.prefer_conflict_pair(&winner, &loser);
        }
        if let Some((target, provider)) = choose
        {
            self.set_runtime_choice(&target, &provider);
        }
        if let Some(target) = clear_choice
        {
            self.clear_runtime_choice(&target);
        }
    }
}

