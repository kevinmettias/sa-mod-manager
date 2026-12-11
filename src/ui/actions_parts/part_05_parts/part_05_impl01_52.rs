
impl SanAndreasModUi
{

    pub(super) fn apply_update_apply(
        &mut self,
        result: Result<UpdateApplyReport, AppError>,
    )
    {
        self.update.progress = None;
        match result
        {
            Ok(report)=> self.show_update_applied(&report),
            Err(err) => self.record_error(err),
        }
    }
}

