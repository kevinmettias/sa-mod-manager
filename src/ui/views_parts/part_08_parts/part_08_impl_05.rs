
impl SanAndreasModUi
{

    fn mod_details_conflicts_tab(&mut self, ui: &mut egui::Ui, id: &str)
    {
        let Some(index) = &self.content.index else {
            ui.label("Run Analyze content (left panel) to compute conflicts.");
            return;
        };
        let conflicts: Vec<&ContentEntry> = index
            .entries
            .iter()
            .filter(|entry| entry.is_conflict() && entry.providers.iter().any(|provider| provider == id))
            .collect();
        if conflicts.is_empty()
        {
            ui.label("None of this mod's files conflict with another enabled mod.");
            return;
        }
        // Report the same winner a run would materialize: profile `winners`
        // overrides can beat load order (or suppress every copy).
        let winners = profile_winner_map(&self.game_root(), &self.selected_profile).unwrap_or_default();
        let adapter = discover_install_at(&self.game_root()).map(|install| install.adapter);
        let mut wins = 0usize;
        let mut overwritten = 0usize;
        let mut undecided = 0usize;
        let mut protected = 0usize;
        let mut documentation = 0usize;
        for entry in &conflicts
        {
            if protected_target_kind(adapter, &entry.target).is_some()
            {
                protected += 1;
                continue;
            }
            if is_documentation_target(&entry.target)
            {
                documentation += 1;
                continue;
            }
            let claims = winner_claims(&winners, &entry.target);
            match pick_effective_winner(&entry.providers, &claims)
            {
                None => undecided += 1,
                Some(winner) if winner == id => wins += 1,
                Some(_) => overwritten += 1,
            }
        }
        ui.label(format!(
            "{} conflicting files: {wins} won, {overwritten} overwritten, {undecided} undecided, {protected} protected (never copied), {documentation} documentation-only",
            conflicts.len()
        ));
        if overwritten > 0
        {
            ui.weak(
                "Move this mod later in the load order to win the overwritten files, or use Keep mine to patch the values you want.",
            );
        }
        let win_color = egui::Color32::from_rgb(
            RUNNING_STATUS_RED,
            RUNNING_STATUS_GREEN,
            RUNNING_STATUS_BLUE,
        );
        let lose_color = ui.visuals().warn_fg_color;
        let preview = self
            .mod_info
            .as_ref()
            .and_then(|details| details.conflict_preview.as_ref());
        let take = if let Some((target, differences)) = preview
        {
            Self::mod_details_conflict_preview(ui, target, differences)
        }
        else
        {
            None
        };
        let mut keep: Option<String> = None;
        let mut values: Option<String> = None;
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                egui::Grid::new("mod_info_conflicts")
                    .striped(true)
                    .num_columns(MODLOADER_GRID_COLUMNS + 1)
                    .min_col_width(LOG_PREVIEW_GRID_MIN_COL_WIDTH)
                    .show(ui, |ui| {
                        ui.strong("File");
                        ui.strong("This mod");
                        ui.strong("Winner");
                        ui.strong("");
                        ui.end_row();
                        for entry in &conflicts
                        {
                            let claims = winner_claims(&winners, &entry.target);
                            let winner = pick_effective_winner(&entry.providers, &claims);
                            ui.monospace(&entry.target);
                            let wins = winner.as_deref() == Some(id);
                            let protected = protected_target_kind(adapter, &entry.target).is_some();
                            let documentation = is_documentation_target(&entry.target);
                            if wins
                            {
                                ui.colored_label(win_color, "wins");
                            }
                            else if protected
                            {
                                ui.colored_label(lose_color, "protected");
                            }
                            else if documentation
                            {
                                ui.colored_label(lose_color, "documentation");
                            }
                            else
                            {
                                ui.colored_label(lose_color, "overwritten");
                            }
                            ui.label(
                                winner.clone().unwrap_or_else(|| "none (winner override)".to_string()),
                            );
                            // A win needs no patch; protected and documentation
                            // targets have no functional value to patch.
                            let patching_does_nothing = wins || protected || documentation;
                            if patching_does_nothing
                            {
                                ui.label("");
                            }
                            else
                            {
                                ui.horizontal(|ui| {
                                    let keep_clicked = ui
                                        .small_button("Keep mine")
                                        .on_hover_text(
                                            "Write this mod's differing values as a profile patch that runs after all copies",
                                        )
                                        .clicked();
                                    if keep_clicked
                                    {
                                        keep = Some(entry.target.clone());
                                    }
                                    let values_clicked = ui
                                        .small_button("Values")
                                        .on_hover_text(
                                            "Show the keyed lines this mod sets that the winner overrides",
                                        )
                                        .clicked();
                                    if values_clicked
                                    {
                                        values = Some(entry.target.clone());
                                    }
                                });
                            }
                            ui.end_row();
                        }
                    });
            });
        if let Some(target) = keep
        {
            self.keep_conflict_values(id, &target);
        }
        if let Some(target) = values
        {
            self.load_conflict_values(id, &target);
        }
        if let Some((target, line_text, section)) = take
        {
            self.keep_conflict_line(&target, &line_text, section.as_deref());
        }
    }
}

