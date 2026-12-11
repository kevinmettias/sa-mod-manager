
impl SanAndreasModUi
{

    /// Show a rolled-back update batch.
    fn show_update_rollback(&mut self, report: &UpdateRollbackReport)
    {
        self.last_error = None;
        self.status = format!("rolled back update batch {}", report.batch.batch_id);
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
        self.rescan_content();
        self.refresh_update_status();
    
    }
}

