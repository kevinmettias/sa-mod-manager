
impl SanAndreasModUi
{

    pub(super) fn refresh_completion_gate(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match collect_completion_gate(&game_root, &profile)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "completion gate: {} ok, {} attention, {} blocked, {} manual, {} unknown",
                    report.summary.ok,
                    report.summary.attention,
                    report.summary.blocked,
                    report.summary.manual,
                    report.summary.unknown
                );
                self.completion_gate = Some(report);
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

