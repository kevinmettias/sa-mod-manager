//! Winner/loser conflict pairs for the profile and the provider choice rows for files load order cannot decide.

use eframe::egui;
use super::super::super::window::ManagerWindow;
use super::super::hint::Explained;
use super::super::hints;
use super::ANALYSIS_NOTES_MAX_HEIGHT;

/// Conflict pairs the center panel lists before pointing at the CLI for the
/// rest; a 160-file profile can have dozens of distinct pairs.
pub(in crate::views) const CONFLICT_PAIR_ROWS_SHOWN: usize = 20;

/// Whether a provider row already has a recorded choice.
pub(in crate::views) enum ChoiceDecision
{
    Recorded,
    Pending,
}

impl ChoiceDecision
{
    pub(in crate::views) fn is_recorded(self) -> bool
    {
        return matches!(self, ChoiceDecision::Recorded);
    }
}

impl ManagerWindow
{

    /// Winner/loser conflict pairs for the profile, with a button per pair that
    /// moves the losing mod after the winning one. Loaded on request (one
    /// content scan), never recomputed per frame.
    pub(in crate::views) fn conflict_pair_panel(&mut self, ui: &mut egui::Ui)
    {
        let mut load = false;
        let mut prefer: Option<(String, String)> = None;
        let mut choose: Option<(String, String)> = None;
        let mut clear_choice: Option<String> = None;
        ui.vertical(|ui| {
                load = ui.button("Show pairs").explained(&hints::mods::SHOW_PAIRS).clicked();
                let Some(report) = self.conflict_report.as_ref() else {
                    return;
                };
                if report.steps.shared > 0
                {
                    ui.weak(format!(
                        "{} files are written by the steps of several mods: {} decided, {} open. Choose the mod under By hand in its details",
                        report.steps.shared, report.steps.decided, report.steps.undecided
                    ))
                    .explained(&hints::mods::STEP_TARGETS);
                }
                if !report.cross_kind.is_empty()
                {
                    ui.weak(format!(
                        "{} file(s) are copied and also written by an external-tool step (the step overwrites the copy; apply one)",
                        report.cross_kind.len()
                    ))
                    .explained(&hints::mods::STEP_OVER_COPY);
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
                        ))
                        .explained(hints::mods::UNDECIDED_FILE.named(&collision.target));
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
                    ))
                    .explained(&hints::mods::ONCE_BEFORE);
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
                        ))
                        .explained(hints::mods::UNDECIDED_FILE.named(&collision.target));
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
                    ui.weak("No conflicting file pairs in this profile.").explained(&hints::mods::NO_PAIRS);
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(ANALYSIS_NOTES_MAX_HEIGHT)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for pair in pairs.iter().take(CONFLICT_PAIR_ROWS_SHOWN)
                        {
                            ui.horizontal(|ui| {
                                let text = format!("Prefer {}", pair.loser);
                                let clicked = ui.small_button(&text).explained(hints::mods::PREFER.named(&text)).clicked();
                                if clicked
                                {
                                    prefer = Some((pair.winner.clone(), pair.loser.clone()));
                                }
                                ui.monospace(format!(
                                    "{} lands over {} for {} shared file(s)",
                                    pair.winner, pair.loser, pair.files
                                ))
                                .explained(&hints::mods::PAIR);
                            });
                        }
                        let hidden_pairs = pairs.len().saturating_sub(CONFLICT_PAIR_ROWS_SHOWN);
                        if hidden_pairs > 0
                        {
                            ui.weak(format!(
                                "{hidden_pairs} more pair(s); `conflicts --by-mod` lists all"
                            ))
                            .explained(&hints::mods::MORE_PAIRS);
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

impl ManagerWindow
{

    /// One "Use N" button per provider for a file load order cannot decide;
    /// hovering names the full mod id. Returns the clicked choice.
    pub(in crate::views) fn provider_choice_row(
        ui: &mut egui::Ui,
        target: &str,
        providers: &[String],
        choice: &mut Option<(String, String)>,
    )
    {
        ui.horizontal(|ui| {
            for (index, provider) in providers.iter().enumerate()
            {
                let text = format!("Use {}", index.saturating_add(1));
                let clicked = ui.small_button(&text).explained(hints::mods::USE_PROVIDER.named(&text).now(provider)).clicked();
                if clicked
                {
                    *choice = Some((target.to_string(), provider.clone()));
                }
            }
        });
    }
}

impl ManagerWindow
{

    /// The "clear" control for a row that already has a recorded decision.
    pub(in crate::views) fn clear_choice_button(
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
        let clicked = ui.small_button("clear").explained(&hints::mods::CLEAR_CHOICE).clicked();
        if clicked
        {
            *clear = Some(target.to_string());
        }
    }
}
