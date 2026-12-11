
impl SanAndreasModUi
{

    pub(super) fn apply_update_check(
        &mut self,
        result: Result<UpdateCheckReport, AppError>,
    )
    {
        match result
        {
            Ok(report)=> self.show_update_check(&report),
            Err(err) => self.record_error(err),
        }
    }
}

