
impl SanAndreasModUi
{

    /// Summarize an update check and refresh the badges.
    fn show_update_check(&mut self, report: &UpdateCheckReport)
    {
        let updates = report
            .items
            .iter()
            .filter(|item| item.status == "update-available")
            .count();
        self.status = format!(
            "update check: {updates} update(s), {} skipped, {} error(s)",
            report.skipped.len(),
            report.errors.len()
        );
        self.last_error = if report.errors.is_empty()
        {
            None
        }
        else
        {
            Some(report.errors.join("; "))
        };
        self.refresh_update_status();
        self.refresh_update_badges();
    
    }
}

