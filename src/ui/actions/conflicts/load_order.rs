//! Solving the load order, preferring a conflict pair's winner and recording runtime choices load order cannot decide.

use super::super::super::san_andreas_mod_ui::SanAndreasModUi;
use super::{LoadOrderReport, apply_load_order, collect_mod_conflict_summary, prefer_conflict_copy, pair_winners, ConflictPreference, set_step_choice, clear_step_choice};

impl SanAndreasModUi
{

    /// Solve the profile's ordering constraints (catalog + per-mod
    /// `priority_above`) and write the result. Mirrors `load-order --apply`;
    /// the constraint evidence stays in the CLI/JSON report.
    /// Summarize a solved load order and refresh the mod list.
    pub(in crate::ui::actions) fn show_load_order_solved(&mut self, profile: &str, report: &LoadOrderReport)
    {
        self.last_error = None;
        let moved = report
            .order
            .iter()
            .filter(|entry| entry.current_order != entry.suggested_order)
            .count();
        let applied = report
            .constraints
            .iter()
            .filter(|constraint| constraint.status == "applied")
            .count();
        self.status = format!(
            "{profile}: load order solved ({moved} moved, {applied} constraint(s) applied)"
        );
        self.refresh();

    }
}

impl SanAndreasModUi
{

    pub(in crate::ui) fn solve_load_order(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match apply_load_order(&game_root, &profile)
        {
            Ok(report)=> self.show_load_order_solved(&profile, &report),
            Err(err) => self.record_error(err),
        }
    }
}

impl SanAndreasModUi
{
    /// Load the profile's winner/loser conflict pairs for the center panel's
    /// order tools. One content scan per request, never per frame.
    pub(in crate::ui) fn load_conflict_pairs(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_mod_conflict_summary(&game_root, &profile)
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: {} conflict pair(s), {} shared external-tool target(s), {} copy-vs-step file(s)",
                    report.pairs.len(),
                    report.steps.shared,
                    report.cross_kind.len()
                );
                self.conflict_report = Some(report);
            }
            Err(err) => self.record_error(err),
        }
    }

    /// Move a pair's loser after its winner, then reload the pairs so the new
    /// order is reflected immediately.
    pub(in crate::ui) fn prefer_conflict_pair(&mut self, winner: &str, loser: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match prefer_conflict_copy(&game_root, &profile, winner, loser)
        {
            Ok(preference) => self.after_prefer_conflict(winner, loser, preference),
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui::actions) fn after_prefer_conflict(&mut self, winner: &str, loser: &str, preference: ConflictPreference)
    {
        self.last_error = None;
        let order = match preference
        {
            ConflictPreference::Moved => "now loads",
            ConflictPreference::AlreadyLoadsAfter => "already loaded",
        };
        self.refresh();
        self.load_conflict_pairs();
        // Said last: reloading the pairs writes its own status.
        match pair_winners(&self.game_root(), &self.selected_profile, loser, winner)
        {
            Ok(winners) => self.status = format!("{loser} {order} after {winner}; {}", winners.summary()),
            Err(reason) =>
            {
                // The order is stored; only the answer to who wins is missing.
                self.status = format!("{loser} {order} after {winner}; {reason}");
            }
        }
    }

    /// Record which provider delivers a file that load order cannot decide (a
    /// copy-vs-step file or a runtime/bootstrap file shipped twice), then
    /// reload the panel so the decision shows immediately.
    pub(in crate::ui) fn set_runtime_choice(&mut self, target: &str, provider: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match set_step_choice(&game_root, &profile, target, provider)
        {
            Ok(_) => self.after_runtime_choice(&profile, target, provider),
            Err(err) => self.record_error(err),
        }
    }

    pub(in crate::ui::actions) fn after_runtime_choice(&mut self, profile: &str, target: &str, provider: &str)
    {
        self.last_error = None;
        self.status = format!("{profile}: use {provider} for {target}");
        self.load_conflict_pairs();
    }

    /// Forget a recorded decision for a file load order cannot settle, then
    /// reload the panel so the row shows as undecided again.
    pub(in crate::ui) fn clear_runtime_choice(&mut self, target: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match clear_step_choice(&game_root, &profile, target)
        {
            Ok(_) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: cleared the decision for {target}");
                self.load_conflict_pairs();
            }
            Err(err) => self.record_error(err),
        }
    }
}
