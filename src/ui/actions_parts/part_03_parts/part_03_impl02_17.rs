
impl SanAndreasModUi
{

    /// Record the load-order-latest provider (what a file copy would keep) for
    /// every undecided shared external-tool target in the profile, the same
    /// decision `step-suggest --apply` writes, then reload the visible steps.
    pub(super) fn suggest_step_defaults(&mut self, open_mod_id: &str)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        let recorded = suggest_step_choices(&game_root, &profile).and_then(|report| {
            let recorded = apply_step_suggestions(&game_root, &profile, &report.suggestions)?;
            Ok((report.undecided, recorded))
        });
        match recorded
        {
            Ok((0, _)) =>
            {
                self.last_error = None;
                self.status = format!("{profile}: every shared external-tool target has a decision");
            }
            Ok((undecided, recorded)) =>
            {
                self.last_error = None;
                self.status = format!(
                    "{profile}: recorded {recorded} load-order default(s) for {undecided} undecided external-tool target(s)"
                );
                self.load_step_targets(open_mod_id);
            }
            Err(err) => self.record_error(err),
        }
    }
}

