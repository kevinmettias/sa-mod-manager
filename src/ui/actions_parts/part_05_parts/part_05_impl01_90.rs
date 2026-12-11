
impl SanAndreasModUi
{

    pub(super) fn apply_environment_built(
        &mut self,
        result: Result<CowBuildReport, AppError>,
    )
    {
        self.environment_progress = None;
        match result
        {
            Ok(report) =>
            {
                self.status = format!(
                    "environment {}: {} base files ({} linked, {} copied), {} overlay files, {}",
                    report.profile,
                    report.stats.base.files,
                    report.stats.base.linked,
                    report.stats.base.copied,
                    report.stats.overlay_files,
                    human_bytes(report.stats.copied_bytes)
                );
                self.last_error = None;
                self.refresh_environment();
            }
            Err(err) => self.record_error(err),
        }
    }
}

