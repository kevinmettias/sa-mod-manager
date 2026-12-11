
impl SanAndreasModUi
{

    pub(super) fn export_experiment_record(&mut self)
    {
        let game_root = self.game_root();
        let profile = self.selected_profile.clone();
        match export_experiment(&game_root, &profile, None)
        {
            Ok(report) =>
            {
                self.status = format!(
                    "experiment record written to {} (digest {})",
                    report.path, report.record.digest
                );
                self.last_error = None;
            }
            Err(err) => self.record_error(err),
        }
    }
}

