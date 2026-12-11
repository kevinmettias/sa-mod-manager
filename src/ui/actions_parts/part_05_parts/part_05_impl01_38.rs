
impl SanAndreasModUi
{

    /// Show the environment verification summary.
    fn show_environment_verified(&mut self, report: &CowVerifyReport)
    {
        let summary = if report.ok
        {
            "verified: every environment file matches the manifest".to_string()
        }
        else
        {
            format!(
                "verify failed: {} missing, {} changed",
                report.missing.len(),
                report.changed.len()
            )
        };
        self.status = summary.clone();
        self.summaries.environment_verify = Some(summary);
        self.last_error = if report.ok
        {
            None
        }
        else
        {
            Some("the environment does not match its manifest; rebuild it".to_string())
        };
    
    }
}

