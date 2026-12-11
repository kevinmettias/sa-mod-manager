
impl SanAndreasModUi
{

    pub(super) fn apply_environment_verified(
        &mut self,
        result: Result<CowVerifyReport, AppError>,
    )
    {
        match result
        {
            Ok(report)=> self.show_environment_verified(&report),
            Err(err) => self.record_error(err),
        }
    }
}

