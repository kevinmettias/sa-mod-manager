
impl SanAndreasModUi
{

    /// Solve the profile's ordering constraints (catalog + per-mod
    /// `priority_above`) and write the result. Mirrors `load-order --apply`;
    /// the constraint evidence stays in the CLI/JSON report.
    /// Summarize a solved load order and refresh the mod list.
    fn show_load_order_solved(&mut self, profile: &str, report: &LoadOrderReport)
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

