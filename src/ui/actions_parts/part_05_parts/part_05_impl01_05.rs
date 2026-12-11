
impl SanAndreasModUi
{

    /// Show a newly detected (unconfirmed) update source.
    fn show_detected_update_source(&mut self, mod_id: &str, report: &UpdateDetectReport)
    {
        let candidate = &report.candidates[0];
        self.status = format!(
            "detected {} source for {mod_id} from {} (unconfirmed); confirm it before checking",
            candidate.source.kind, candidate.evidence
        );
        self.last_error = None;
        if let Err(err) = self.reload_state()
        {
            self.record_error(err);
        }
    
    }
}

