//! The Conflicts tab of the mod info window: conflicted files with inline keyed-override evidence.

use eframe::egui;
use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{ContentEntry, profile_winner_map, protected_target_kind_for_context, is_documentation_target, winner_claims, pick_effective_winner, RUNNING_STATUS_RED, RUNNING_STATUS_GREEN, RUNNING_STATUS_BLUE, MODLOADER_GRID_COLUMNS, LOG_PREVIEW_GRID_MIN_COL_WIDTH, ProviderDifference, pair_lines_by_key, key_value_of_line};

/// How many keyed override lines the Conflicts tab previews for one file.
pub(in crate::ui::views) const MOD_CONFLICT_PREVIEW_PAIRS: usize = 40;

impl SanAndreasModUi
{

    pub(in crate::ui::views) fn mod_details_conflicts_tab(&mut self, ui: &mut egui::Ui, id: &str)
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
        let context = crate::game::GameContext::resolve(&self.game_root());
        let adapter = context.adapter();
        let mut wins = 0usize;
        let mut overwritten = 0usize;
        let mut undecided = 0usize;
        let mut protected = 0usize;
        let mut documentation = 0usize;
        for entry in &conflicts
        {
            if protected_target_kind_for_context(Some(&context), adapter, &entry.target).is_some()
            {
                protected = protected.saturating_add(1);
                continue;
            }
            if is_documentation_target(&entry.target)
            {
                documentation = documentation.saturating_add(1);
                continue;
            }
            let claims = winner_claims(&winners, &entry.target);
            match pick_effective_winner(&entry.providers, &claims)
            {
                None => undecided = undecided.saturating_add(1),
                Some(winner) if winner == id => wins = wins.saturating_add(1),
                Some(_) => overwritten = overwritten.saturating_add(1),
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
                            let protected = protected_target_kind_for_context(Some(&context), adapter, &entry.target).is_some();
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

impl SanAndreasModUi
{

    /// Inline evidence for one conflicted file: the keyed lines this mod sets
    /// that the winner overrides, capped so a large token table cannot flood
    /// the tab while it stays readable at a glance. Returns the line whose
    /// "Take mine" button was clicked as `(target, line text, section)`.
    pub(in crate::ui::views) fn mod_details_conflict_preview(
        ui: &mut egui::Ui,
        target: &str,
        differences: &[ProviderDifference],
    ) -> Option<(String, String, Option<String>)>
    {
        ui.separator();
        ui.strong(format!("This mod's values in {target}"));
        let mut take: Option<(String, String, Option<String>)> = None;
        let mut shown = 0usize;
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
                shown = shown.saturating_add(1);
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
