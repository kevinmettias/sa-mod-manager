
impl SanAndreasModUi
{

    pub(super) fn apply_environment_launched(
        &mut self,
        result: Result<CowLaunchReport, AppError>,
    )
    {
        match result
        {
            Ok(report) =>
            {
                self.last_error = None;
                self.status = format!(
                    "launched isolated environment for {} (pid {})",
                    report.profile, report.pid
                );
                self.refresh_environment();
            }
            Err(err) => self.record_error(err),
        }
    }
}

