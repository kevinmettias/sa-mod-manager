
impl SanAndreasModUi
{

    /// Summarize a profile preflight for the health panel.
    fn show_preflight(&mut self, profile: &str, outcome: &PreflightOutcome)
    {
        let blocked = outcome.is_blocked();
        let mut text = if outcome.blockers.is_empty()
        {
            if outcome.warnings.is_empty()
            {
                format!("preflight clear for `{profile}`")
            }
            else
            {
                format!(
                    "preflight clear for `{profile}` ({} warning(s))",
                    outcome.warnings.len()
                )
            }
        }
        else
        {
            format!("{} blocker(s) for `{profile}`", outcome.blockers.len())
        };
        for blocker in &outcome.blockers
        {
            text.push_str("\n- ");
            text.push_str(blocker);
        }
        for warning in &outcome.warnings
        {
            text.push_str("\nwarning: ");
            text.push_str(warning);
        }
        self.last_error = None;
        self.preflight_blocked = blocked;
        self.summaries.preflight = Some(text);
    
    }
}

