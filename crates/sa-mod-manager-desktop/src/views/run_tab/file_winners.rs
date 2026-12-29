//! The per-file winner editor.

use eframe::egui;
use super::super::hint::Explained;
use super::super::hints;
use super::super::icons::Icon;
use super::rules_in_words;
use super::super::page_parts::{fold_card, kept_line, told, text_field};
use super::super::super::window::{
    ROW_HEIGHT, ManagerWindow,
};
use super::{BTreeSet, WIDE_FIELD_WIDTH, MEDIUM_FIELD_WIDTH};

impl ManagerWindow
{
    /// The rules of the profile that give files to one of its mods, as the
    /// user wrote them: a pattern with the id of the mod. What a run deploys
    /// comes from the resolved deployment.
    pub(in crate::views) fn winner_rules(&self) -> Vec<(String, String)>
    {
        let winners = self.state.selected_profile.as_ref().and_then(|profile| return profile.extra.get("winners"));
        return winners
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(pattern, winner)| return Some((pattern.clone(), winner.as_str()?.to_string())))
            .collect();
    }

    /// Render the per-file winner editor.
    pub(in crate::views) fn run_panel_winners(&mut self, ui: &mut egui::Ui)
    {
        let winners = self.winner_rules();
        let example = format!(
            "{}/Mod/file.dat",
            self.content_categories().loader_folders().folder().unwrap_or("folder")
        );
        let count = rules_in_words(winners.len(), "Which mod provides a file that several mods bring");
        fold_card(Icon::Flag, &hints::launch::WINNERS, &count).show(ui, |ui| {
            told(ui, "The order of the mods decides, unless a file is given to one of them here.");
            let enabled_ids: BTreeSet<String> = self
                .state
                .selected_profile
                .as_ref()
                .map(|profile| {
                    profile
                        .mods
                        .iter()
                        .filter(|entry| entry.enabled)
                        .map(|entry| entry.id.clone())
                        .collect()
                })
                .unwrap_or_default();
            let mut remove: Option<String> = None;
            for (pattern, winner) in &winners
            {
                let is_enabled = enabled_ids.iter().any(|id| id.eq_ignore_ascii_case(winner));
                let warning = (!is_enabled).then_some([
                    "Not enabled",
                    "No mod with this id is turned on in the profile, so Play stops here until \
                     it is turned on or this rule is taken away.",
                ]);
                if kept_line(ui, &format!("{pattern}  →  {winner}"), warning)
                {
                    remove = Some(pattern.clone());
                }
            }
            if let Some(pattern) = remove
            {
                self.remove_file_winner(&pattern);
            }
            ui.horizontal(|ui| {
                ui.add_sized(
                    [WIDE_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.winner_pattern)
                        .hint_text(&example),
                )
                .explained(&hints::launch::WINNER_FILE);
                ui.add_sized(
                    [MEDIUM_FIELD_WIDTH, ROW_HEIGHT],
                    text_field(&mut self.inputs.winner_mod)
                        .hint_text("mod-id"),
                )
                .explained(&hints::launch::WINNER_MOD);
                if ui.button("Set winner").explained(&hints::launch::WINNER_SET).clicked()
                {
                    self.add_file_winner();
                }
            });
        });

    }
}
