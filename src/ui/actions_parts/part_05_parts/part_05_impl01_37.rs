
impl SanAndreasModUi
{

    /// Show the applied update batch and its rebuilt environment.
    fn show_update_applied(&mut self, report: &UpdateApplyReport)
    {
        let applied = report
            .batch
            .items
            .iter()
            .filter(|item| item.status == "applied")
            .count();
        let mut status = format!(
            "update batch {}: {applied}/{} applied",
            report.batch.batch_id,
            report.batch.items.len()
        );
        if let Some(environment) = &report.environment_rebuilt
        {
            status.push_str(&format!("; environment rebuilt: {environment}"));
        }
        self.last_error = report
            .batch
            .items
            .iter()
            .find_map(|item| item.error.clone());
        self.update.last_batch = Some(report.batch.clone());
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.rescan_content();
        self.refresh_update_status();
        self.status = status;
    
    }
}

